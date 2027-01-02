//! Phase 4's second test: can two apps on a phone share one paper library?
//!
//! Each app hands over the folder its user picked; everything that touches the
//! folder is bmlib's own `library`, as in the real app.

use std::ffi::{c_char, CStr, CString};
use std::path::{Path, PathBuf};
use std::time::Instant;

use bmlib::library::{
    find, find_digest, sha256_hex, FileRef, Installation, Library, LibraryError, PaperIds,
    PaperInfo, SourceKind, MARKER_FILE,
};
use serde_json::{json, Value};

/// A real trial, the paper both apps save and look for.
const PAPER: &[u8] =
    include_bytes!("../../../crates/studyanalyzer-core/tests/fixtures/real_rct.xml");
const PMID: &str = "42945162";

/// The library's own folder inside the one picked: iOS's folder picker cannot
/// make a folder, and a library never mixes with the user's own files.
const SUBFOLDER: &str = "Paper library test";

/// The library in the `picked` folder: that folder when it is one already,
/// else its [`SUBFOLDER`].
fn library_in(picked: &Path) -> PathBuf {
    if picked.join(MARKER_FILE).exists() {
        picked.to_owned()
    } else {
        picked.join(SUBFOLDER)
    }
}

/// The paper as an app knows it.
fn paper() -> Result<PaperInfo, LibraryError> {
    Ok(PaperInfo {
        ids: PaperIds::canonical(Some(PMID), None, None)?,
        title: Some("Library test paper".into()),
        year: Some(2026),
        first_author: Some("Test".into()),
    })
}

/// Saves the paper as `app`, or records its use where the bytes are there
/// already, as StudyAnalyzer's intake does. Makes the library's folder.
pub fn save(picked: &Path, app: &str) -> Result<Value, Box<dyn std::error::Error>> {
    let who = Installation::new(app, "phone", app)?;
    let root = library_in(picked);
    std::fs::create_dir_all(&root)?;
    let library = Library::open(&root)?;
    let there = find_digest(&library.scan()?, &sha256_hex(PAPER), Some(SourceKind::Jats));
    let wrote = there.is_none();
    let file = match there {
        Some(file) => {
            library.record_use(&who, &paper()?, &file)?;
            file
        }
        None => library.save(&who, &paper()?, PAPER, SourceKind::Jats, "test")?,
    };
    Ok(json!({"wrote_the_file": wrote, "folder": file.folder, "file": file.name}))
}

/// What the library holds, and every file of the paper read with its digest
/// checked. Makes no folder.
pub fn check(picked: &Path) -> Result<Value, Box<dyn std::error::Error>> {
    let library = Library::open(&library_in(picked))?;
    let scan = library.scan()?;
    let mut files = Vec::new();
    for folder in find(&scan, &paper()?.ids) {
        for name in &folder.files_on_disk {
            let entry = folder
                .records
                .iter()
                .flat_map(|r| &r.files)
                .find(|f| &f.name == name);
            let Some(entry) = entry else {
                files.push(json!({"file": name, "error": "in no record"}));
                continue;
            };
            let read = library.read(&FileRef {
                folder: folder.folder.clone(),
                name: name.clone(),
                sha256: entry.sha256.clone(),
                kind: entry.kind,
            });
            let used_by: Vec<_> = folder
                .used_by(&entry.sha256)
                .iter()
                .map(|i| &i.app)
                .collect();
            files.push(match read {
                Ok(bytes) => json!({"file": name, "bytes": bytes.len(), "used_by": used_by}),
                Err(e) => json!({"file": name, "error": e.to_string(), "used_by": used_by}),
            });
        }
    }
    let problems: Vec<_> = scan.problems.iter().map(|p| format!("{p:?}")).collect();
    Ok(json!({"papers": scan.folders.len(), "files": files, "problems": problems}))
}

/// Runs `step` (`save` or `check`) on the folder `root` as `app`; the answer
/// is JSON, with `error` where it failed. Free it with [`spike_free`].
///
/// # Safety
/// The three are valid C strings.
#[no_mangle]
pub unsafe extern "C" fn spike_step(
    step: *const c_char,
    root: *const c_char,
    app: *const c_char,
) -> *mut c_char {
    let text = |p| CStr::from_ptr(p).to_string_lossy().into_owned();
    let (step, root, app) = (text(step), text(root), text(app));
    let began = Instant::now();
    let result = match step.as_str() {
        "save" => save(Path::new(&root), &app),
        _ => check(Path::new(&root)),
    };
    let mut answer = result.unwrap_or_else(|e| json!({"error": e.to_string()}));
    answer["ms"] = json!(began.elapsed().as_millis() as u64);
    CString::new(answer.to_string())
        .expect("JSON holds no NUL")
        .into_raw()
}

/// Frees an answer of [`spike_step`].
///
/// # Safety
/// `answer` came from [`spike_step`] and is freed once.
#[no_mangle]
pub unsafe extern "C" fn spike_free(answer: *mut c_char) {
    drop(CString::from_raw(answer));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The second app finds the first one's file and writes no copy.
    #[test]
    fn two_apps_keep_one_file() {
        let root = std::env::temp_dir().join(format!("library-phone-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        // The user's own file, which a library must not mix with.
        std::fs::write(root.join("mine.pdf"), b"mine").unwrap();
        assert!(check(&root).is_err());
        assert!(!root.join(SUBFOLDER).exists());
        assert_eq!(save(&root, "liba").unwrap()["wrote_the_file"], true);
        assert_eq!(save(&root, "libb").unwrap()["wrote_the_file"], false);
        let seen = check(&root).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(seen["papers"], 1);
        assert_eq!(seen["files"].as_array().unwrap().len(), 1);
        assert_eq!(seen["files"][0]["used_by"], json!(["liba", "libb"]));
        assert_eq!(seen["files"][0]["bytes"], PAPER.len());
    }
}
