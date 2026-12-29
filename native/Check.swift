import SwiftUI
import Metal

struct Report: Decodable, Sendable {
    let schema: Int
    let arm: Bool?
    let system: String
    let rosettaFile: Bool
    let freeBytes: UInt64?
    let storage: String

    static func read() throws -> Report {
        let task = Process()
        task.executableURL = Bundle.main.bundleURL.appendingPathComponent("Contents/Helpers/preflight")
        let pipe = Pipe()
        task.standardOutput = pipe
        try task.run()
        let data = pipe.fileHandleForReading.readDataToEndOfFile()
        task.waitUntilExit()
        let value = try JSONDecoder().decode(Self.self, from: data)
        guard task.terminationStatus == 0, value.schema == 1 else {
            throw CocoaError(.fileReadCorruptFile)
        }
        return value
    }
}

struct PreflightView: View {
    @State private var report: Report?
    @State private var failed = false
    @State private var refresh = 0
    private let gpu = MTLCreateSystemDefaultDevice()?.name
    private let os = ProcessInfo.processInfo.operatingSystemVersion
    private let memory = ProcessInfo.processInfo.physicalMemory >> 30

    private func check(_ title: String, _ detail: String, _ passed: Bool) -> some View {
        HStack(spacing: 12) {
            Image(systemName: passed ? "checkmark.circle.fill" : "exclamationmark.triangle.fill")
                .foregroundStyle(passed ? Color.green : Color.orange)
                .accessibilityLabel(passed ? "Detected" : "Review")
            Text(title).fontWeight(.medium)
            Spacer()
            Text(detail).foregroundStyle(.secondary).multilineTextAlignment(.trailing)
        }
        .padding(.vertical, 7)
        .accessibilityElement(children: .combine)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack(spacing: 14) {
                Image(nsImage: NSApp.applicationIconImage).resizable().frame(width: 60, height: 60)
                VStack(alignment: .leading, spacing: 4) {
                    Text("CS2Kit").foregroundStyle(.secondary).font(.headline)
                    Text("Check this Mac").font(.largeTitle.bold())
                }
            }
            if let r = report {
                GroupBox {
                    VStack(spacing: 3) {
                        check("Apple silicon and Metal", "\(gpu ?? "Unknown GPU") · \(memory) GiB RAM",
                              gpu != nil && r.arm == true)
                        Divider()
                        check("macOS", "\(os.majorVersion).\(os.minorVersion).\(os.patchVersion)" +
                              (r.system == "candidate" ? "" : " · Outside tested range"), r.system == "candidate")
                        Divider()
                        check("Rosetta runtime", r.rosettaFile ? "File present" : "Could not confirm", r.rosettaFile)
                        Divider()
                        check("Home volume", r.freeBytes.map { "\($0 >> 30) GiB available" } ?? "Unknown",
                              r.storage == "estimateMet")
                    }.padding(9)
                }
                Text("Allow about 90 GiB for a fresh install. A runtime file alone cannot prove Steam or the game will launch.")
                    .foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            } else if failed {
                Label("Could not read the bundled checker. Rebuild the preview and try again.",
                      systemImage: "exclamationmark.triangle")
            } else {
                ProgressView("Reading local system information…")
            }
            HStack {
                Text("Read-only preview · No data sent").font(.callout).foregroundStyle(.secondary)
                Spacer()
                Button("Check Again") { refresh += 1 }
                    .keyboardShortcut("r", modifiers: .command)
                    .disabled(report == nil && !failed)
            }
        }
        .padding(24)
        .frame(width: 530)
        .task(id: refresh) {
            failed = false
            report = nil
            do {
                report = try await Task.detached { try Report.read() }.value
            } catch {
                failed = true
            }
        }
    }
}

@main
struct CheckApp: App {
    var body: some Scene {
        Window("CS2Kit Check", id: "check") {
            PreflightView().frame(minHeight: 420)
        }
        .windowResizability(.contentSize)
    }
}
