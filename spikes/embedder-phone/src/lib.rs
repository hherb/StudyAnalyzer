//! Phase 4's measurement: the search model's speed and memory on a phone.
//!
//! Embeds one real paper's chunks in the app's own batches, `passes` times
//! over, and prints one JSON line per step. `context` 0 runs bmlib's
//! `Embedder` as the app does; another value runs the same model in a llama.cpp
//! context of that many tokens, to see what the 8192-token one costs.

use std::ffi::{c_char, c_int, CStr};
use std::io::Write;
use std::num::NonZeroU32;
use std::path::Path;
use std::time::Instant;

use bmlib::embed::store::INDEX_BATCH_SIZE;
use bmlib::embed::{
    query_text, truncate_and_normalize, Embedder, ARCTIC_EMBED_L_V2_F16, ARCTIC_EMBED_L_V2_Q8_0,
};
use bmlib::fulltext::canonical::{
    canonical_from_jats, chunk_canonical, DEFAULT_MAX_CHARS, DEFAULT_OVERLAP_CHARS,
};
use llama_cpp_2::context::params::{LlamaContextParams, LlamaPoolingType};
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::llama_batch::LlamaBatch;
use llama_cpp_2::model::params::LlamaModelParams;
use llama_cpp_2::model::LlamaModel;
use serde_json::{json, Value};

const PAPER: &str = include_str!("../../../crates/studyanalyzer-core/tests/fixtures/real_rct.xml");
const QUERY: &str = "Was the primary outcome analysed by intention to treat?";
const QUERY_RUNS: usize = 5;
/// A cell of a results table: many tokens for its characters.
const TABLE_CELL: &str = "0.83 (0.71–0.97), p=0.021; ";

/// Any error of a run: it is printed, never handled.
type Failure = Box<dyn std::error::Error>;

/// Asks the host for its thermal state: iOS's 0 (nominal) to 3 (critical), -1 on
/// a Mac, which is not asked.
pub type HostState = extern "C" fn() -> c_int;

/// This process's memory in MB: what the system charges it with now, the most
/// it was ever charged with, what of it is in RAM (mapped weights included), and
/// what it may still take (null on a Mac, which sets no limit).
fn memory() -> Value {
    extern "C" {
        // In iOS's libSystem, but declared by `libc` for macOS only.
        fn proc_pid_rusage(pid: c_int, flavor: c_int, buffer: *mut libc::c_void) -> c_int;
        #[cfg(target_os = "ios")]
        fn os_proc_available_memory() -> usize;
    }
    let mb = |bytes: u64| bytes / 1_000_000;
    // SAFETY: a plain C struct of integers, filled by the call for our own pid.
    let usage = unsafe {
        let mut usage: libc::rusage_info_v4 = std::mem::zeroed();
        let code = proc_pid_rusage(
            libc::getpid(),
            libc::RUSAGE_INFO_V4,
            std::ptr::addr_of_mut!(usage).cast(),
        );
        assert_eq!(code, 0, "proc_pid_rusage");
        usage
    };
    #[cfg(target_os = "ios")]
    // SAFETY: takes nothing and returns a number.
    let left = Some(unsafe { os_proc_available_memory() } as u64);
    #[cfg(not(target_os = "ios"))]
    let left: Option<u64> = None;
    json!({
        "footprint": mb(usage.ri_phys_footprint),
        "peak": mb(usage.ri_lifetime_max_phys_footprint),
        "resident": mb(usage.ri_resident_size),
        "left": left.map(mb),
    })
}

/// Prints one step's JSON line: its time, the memory and the thermal state after it.
fn say(step: &str, seconds: f64, thermal: HostState, extra: Value) {
    println!(
        "{}",
        json!({"step": step, "s": (seconds * 1000.0).round() / 1000.0, "mb": memory(),
               "thermal": thermal(), "x": extra})
    );
    let _ = std::io::stdout().flush();
}

/// Embeds as documents, in the context the run asked for.
enum Engine {
    App(Embedder),
    Sized(LlamaBackend, LlamaModel, u32),
}

impl Engine {
    /// One vector per text, in order. A text longer than the context is an error,
    /// never cut.
    fn embed(&mut self, texts: &[&str]) -> Result<Vec<Vec<f32>>, Failure> {
        match self {
            Engine::App(embedder) => Ok(embedder.embed_documents(texts)?),
            Engine::Sized(backend, model, tokens) => {
                let params = LlamaContextParams::default()
                    .with_n_ctx(NonZeroU32::new(*tokens))
                    .with_n_batch(*tokens)
                    .with_n_ubatch(*tokens)
                    .with_n_seq_max(INDEX_BATCH_SIZE as u32)
                    .with_embeddings(true)
                    .with_pooling_type(LlamaPoolingType::Cls);
                let mut context = model.new_context(backend, params)?;
                let ids: Vec<_> = texts
                    .iter()
                    .map(|t| model.vocab().tokenize(t.as_bytes(), true, false))
                    .collect();
                let mut vectors = Vec::with_capacity(texts.len());
                let mut from = 0;
                while from < ids.len() {
                    let (mut to, mut used) = (from, 0);
                    while to < ids.len() && used + ids[to].len() <= *tokens as usize {
                        used += ids[to].len();
                        to += 1;
                    }
                    if to == from {
                        return Err(format!("a text of {} tokens", ids[from].len()).into());
                    }
                    let mut batch = LlamaBatch::new(*tokens as usize, INDEX_BATCH_SIZE as i32);
                    for (sequence, text) in (0..).zip(&ids[from..to]) {
                        batch.add_sequence(text, sequence, true)?;
                    }
                    context.clear_kv_cache();
                    context.decode(&mut batch)?;
                    for sequence in 0..(to - from) as i32 {
                        let raw = context.embeddings_seq_ith(sequence)?;
                        vectors.push(truncate_and_normalize(raw).map_err(|e| e.to_string())?);
                    }
                    from = to;
                }
                Ok(vectors)
            }
        }
    }
}

/// The whole run: load, a question, the paper `passes` times (the first pass's
/// vectors go to `vectors`), questions again, and one batch of table-like chunks.
fn measure(
    model: &Path,
    vectors: &Path,
    context: u32,
    passes: usize,
    thermal: HostState,
) -> Result<(), Failure> {
    // Emptied first, so a run that fails leaves no earlier run's vectors behind.
    std::fs::write(vectors, [])?;
    let article = bmlib::fulltext::jats_reader::parse(PAPER)?;
    let canonical = canonical_from_jats(&article);
    let chunks = chunk_canonical(&canonical, DEFAULT_MAX_CHARS, DEFAULT_OVERLAP_CHARS)?;
    let texts: Vec<&str> = chunks
        .iter()
        .map(|c| {
            canonical
                .span_text(c.span)
                .ok_or("a chunk outside the text")
        })
        .collect::<Result<_, _>>()?;
    say(
        "start",
        0.0,
        thermal,
        json!({"model": model.file_name().map(|n| n.to_string_lossy()),
        "chunks": texts.len(), "context": context,
        "characters": canonical.text.chars().count()}),
    );

    let clock = Instant::now();
    let mut engine = if context == 0 {
        let size = std::fs::metadata(model)?.len();
        let pinned = [ARCTIC_EMBED_L_V2_F16, ARCTIC_EMBED_L_V2_Q8_0]
            .into_iter()
            .find(|m| m.size == size)
            .ok_or("not one of bmlib's model files")?;
        Engine::App(Embedder::load_model(&pinned, model)?)
    } else {
        let mut backend = LlamaBackend::init()?;
        // As bmlib does: its log would run into the JSON lines.
        backend.void_logs();
        let params = LlamaModelParams::default().with_n_gpu_layers(999);
        let loaded = LlamaModel::load_from_file(&backend, model, &params)?;
        Engine::Sized(backend, loaded, context)
    };
    say("load", clock.elapsed().as_secs_f64(), thermal, Value::Null);

    let clock = Instant::now();
    engine.embed(&[&query_text(QUERY)])?;
    say(
        "first query",
        clock.elapsed().as_secs_f64(),
        thermal,
        Value::Null,
    );

    for pass in 0..passes {
        let clock = Instant::now();
        let mut all = Vec::with_capacity(texts.len());
        for batch in texts.chunks(INDEX_BATCH_SIZE) {
            all.extend(engine.embed(batch)?);
        }
        let seconds = clock.elapsed().as_secs_f64();
        say(
            "paper",
            seconds,
            thermal,
            json!({"pass": pass,
            "chunks_per_s": (all.len() as f64 / seconds * 10.0).round() / 10.0}),
        );
        if pass == 0 {
            let bytes: Vec<u8> = all.iter().flatten().flat_map(|v| v.to_le_bytes()).collect();
            std::fs::write(vectors, bytes)?;
        }
    }

    let clock = Instant::now();
    for _ in 0..QUERY_RUNS {
        engine.embed(&[&query_text(QUERY)])?;
    }
    say(
        "query",
        clock.elapsed().as_secs_f64() / QUERY_RUNS as f64,
        thermal,
        Value::Null,
    );

    // One batch of the app's largest chunks, as a paper's results tables give.
    // Last, since it may be more memory than the phone allows.
    let table: String = TABLE_CELL.chars().cycle().take(DEFAULT_MAX_CHARS).collect();
    let clock = Instant::now();
    engine.embed(&vec![table.as_str(); INDEX_BATCH_SIZE])?;
    say(
        "table batch",
        clock.elapsed().as_secs_f64(),
        thermal,
        Value::Null,
    );
    drop(engine);
    say("unloaded", 0.0, thermal, Value::Null);
    Ok(())
}

/// Runs the measurement; 0 when it finished. A failure is printed.
///
/// # Safety
///
/// `model` and `vectors` are NUL-terminated paths that outlive the call.
#[no_mangle]
pub unsafe extern "C" fn spike_run(
    model: *const c_char,
    vectors: *const c_char,
    context: u32,
    passes: u32,
    thermal: HostState,
) -> c_int {
    // SAFETY: the caller's contract.
    let (model, vectors) = unsafe { (CStr::from_ptr(model), CStr::from_ptr(vectors)) };
    let (model, vectors) = (model.to_string_lossy(), vectors.to_string_lossy());
    match measure(
        Path::new(&*model),
        Path::new(&*vectors),
        context,
        passes as usize,
        thermal,
    ) {
        Ok(()) => 0,
        Err(e) => {
            println!(
                "{}",
                json!({"step": "failed", "error": e.to_string(), "mb": memory()})
            );
            1
        }
    }
}
