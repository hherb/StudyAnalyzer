import SwiftUI
import UniformTypeIdentifiers

@_silgen_name("spike_step")
func spikeStep(_ step: UnsafePointer<CChar>, _ root: UnsafePointer<CChar>,
               _ app: UnsafePointer<CChar>) -> UnsafeMutablePointer<CChar>
@_silgen_name("spike_free")
func spikeFree(_ answer: UnsafeMutablePointer<CChar>)

/// Which of the two apps this is: `liba` (stands for MedicalFactChecker, it
/// sends) or `libb` (stands for StudyAnalyzer, it is opened by a link).
let me = Bundle.main.object(forInfoDictionaryKey: "SpikeApp") as? String ?? "?"
let bookmarkKey = "folder"

/// The steps taken, on screen and in Documents/log.jsonl.
@Observable
final class Steps {
    /// The last step in a sentence, the only thing shown.
    var status = ""

    func say(_ step: String, _ answer: String) {
        let line = "{\"app\":\"\(me)\",\"at\":\"\(Date.now.ISO8601Format())\",\"step\":\"\(step)\",\"answer\":\(answer)}"
        print(line)
        status = sentence(step, answer)
        let log = URL.documentsDirectory.appending(path: "log.jsonl")
        do {
            if !FileManager.default.fileExists(atPath: log.path) { try Data().write(to: log) }
            let file = try FileHandle(forWritingTo: log)
            defer { try? file.close() }
            try file.seekToEnd()
            try file.write(contentsOf: Data((line + "\n").utf8))
        } catch {
            status = "❌ The log could not be written: \(error.localizedDescription)"
        }
    }

    /// A step's answer in plain words.
    func sentence(_ step: String, _ answer: String) -> String {
        let all = (try? JSONSerialization.jsonObject(with: Data(answer.utf8))) as? [String: Any] ?? [:]
        let library = all["library"] as? [String: Any] ?? all
        if let error = library["error"] as? String {
            if error.contains("no folder chosen") { return "Next: tap Choose folder." }
            if error.contains("no such folder") { return "Folder chosen. No library in it yet: tap Save." }
            return "❌ \(error)"
        }
        if let wrote = library["wrote_the_file"] as? Bool {
            return wrote ? "✅ Saved. This app wrote the file."
                : "✅ The file was there already. No second copy was made."
        }
        if let files = library["files"] as? [[String: Any]] {
            let bad = files.compactMap { $0["error"] as? String }
            if let first = bad.first { return "❌ \(first)" }
            let users = files.flatMap { $0["used_by"] as? [String] ?? [] }.joined(separator: " and ")
            return files.isEmpty ? "The library is there, but it holds no paper."
                : "✅ Found and read the paper (\(files.count) file, used by \(users)).\n\nStep: \(step)"
        }
        return "\(step): \(answer)"
    }

    func quoted(_ text: String) -> String {
        String(decoding: (try? JSONEncoder().encode(text)) ?? Data("\"?\"".utf8), as: UTF8.self)
    }

    /// Keeps the folder the user picked, as a bookmark.
    func choose(_ result: Result<URL, Error>) {
        do {
            let url = try result.get()
            let started = url.startAccessingSecurityScopedResource()
            defer { if started { url.stopAccessingSecurityScopedResource() } }
            // No options: `.withSecurityScope` is the Mac's.
            UserDefaults.standard.set(try url.bookmarkData(), forKey: bookmarkKey)
            say("choose", "{\"access\":\(started),\"path\":\(quoted(url.path))}")
        } catch {
            say("choose", "{\"error\":\(quoted(error.localizedDescription))}")
        }
        run("check", why: "after choosing")
    }

    /// Resolves the bookmark and runs one step of the Rust side in the folder.
    func run(_ step: String, why: String) {
        guard let data = UserDefaults.standard.data(forKey: bookmarkKey) else {
            return say("\(step) (\(why))", "{\"error\":\"no folder chosen yet\"}")
        }
        do {
            var stale = false
            let url = try URL(resolvingBookmarkData: data, bookmarkDataIsStale: &stale)
            let started = url.startAccessingSecurityScopedResource()
            defer { if started { url.stopAccessingSecurityScopedResource() } }
            let answer = spikeStep(step, url.path, me)
            defer { spikeFree(answer) }
            say("\(step) (\(why))", "{\"access\":\(started),\"stale\":\(stale),\"library\":\(String(cString: answer))}")
        } catch {
            say("\(step) (\(why))", "{\"error\":\(quoted(error.localizedDescription))}")
        }
    }
}

@main
struct SpikeApp: App {
    @State private var steps = Steps()
    @State private var choosing = false

    var body: some Scene {
        WindowGroup {
            VStack(spacing: 16) {
                Text(me == "liba" ? "Library A" : "Library B").font(.largeTitle)
                Button("1. Choose folder") { choosing = true }
                if me == "liba" {
                    Button("2. Save the paper") { steps.run("save", why: "button") }
                    Button("3. Open in Library B") {
                        UIApplication.shared.open(URL(string: "libraryspikeb://open?pmid=42945162")!) { opened in
                            steps.say("link", "{\"opened\":\(opened)}")
                        }
                    }
                } else {
                    Button("2. Save the same paper") { steps.run("save", why: "button") }
                }
                Button("Check") { steps.run("check", why: "button") }
                Text(steps.status).font(.title3).multilineTextAlignment(.center).padding(.top)
                Spacer()
            }
            .buttonStyle(.bordered)
            .padding()
            .fileImporter(isPresented: $choosing, allowedContentTypes: [.folder]) { steps.choose($0) }
            .onAppear { steps.run("check", why: "launch") }
            .onOpenURL { steps.run("check", why: "link \($0.query() ?? "")") }
        }
    }
}
