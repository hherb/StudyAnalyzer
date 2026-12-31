import SwiftUI

@_silgen_name("spike_run")
func spikeRun(_ model: UnsafePointer<CChar>, _ vectors: UnsafePointer<CChar>, _ context: UInt32,
              _ passes: UInt32, _ thermal: @convention(c) () -> Int32) -> Int32

/// Runs the measurement its environment asks for, then quits: MODEL (a file in
/// Documents), CONTEXT and PASSES.
@main
struct SpikeApp: App {
    init() {
        let environment = ProcessInfo.processInfo.environment
        let documents = URL.documentsDirectory
        let model = environment["MODEL"] ?? ""
        guard let context = UInt32(environment["CONTEXT"] ?? ""),
              let passes = UInt32(environment["PASSES"] ?? "") else {
            fatalError("CONTEXT and PASSES must be numbers")
        }
        let thread = Thread {
            let code = spikeRun(documents.appending(path: model).path,
                                documents.appending(path: "\(model)-\(context).bin").path,
                                context, passes,
                                { Int32(ProcessInfo.processInfo.thermalState.rawValue) })
            print("exit \(code)")
            exit(code)
        }
        thread.stackSize = 8 << 20
        thread.start()
    }

    var body: some Scene {
        WindowGroup {
            Text("Measuring the search model.\nLeave this open.").padding()
                // Not in `init`: there is no `UIApplication` yet, so it would do nothing.
                .onAppear { UIApplication.shared.isIdleTimerDisabled = true }
        }
    }
}
