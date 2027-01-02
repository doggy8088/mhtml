import AppKit
import SwiftUI

private final class AppDelegate: NSObject, NSApplicationDelegate {
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool {
        true
    }
}

private struct ExtensionStatus {
    var registered: Bool
    var enabled: Bool
    var rawDetail: String

    var label: String {
        if !registered {
            return "尚未註冊"
        }
        return enabled ? "已註冊並啟用" : "已註冊（尚未啟用）"
    }

    var color: Color {
        if !registered {
            return .orange
        }
        return enabled ? .green : .orange
    }
}

private func queryExtensionStatus() -> ExtensionStatus {
    let process = Process()
    process.executableURL = URL(fileURLWithPath: "/usr/bin/pluginkit")
    process.arguments = ["-m", "-v", "-D", "-i", QuickLookConstants.extensionBundleID]
    let stdout = Pipe()
    process.standardOutput = stdout
    process.standardError = Pipe()

    do {
        try process.run()
        let data = stdout.fileHandleForReading.readDataToEndOfFile()
        process.waitUntilExit()
        let text = String(decoding: data, as: UTF8.self)
        for line in text.split(separator: "\n") {
            let trimmed = line.trimmingCharacters(in: .whitespaces)
            guard trimmed.contains(QuickLookConstants.extensionBundleID) else { continue }
            if trimmed.hasPrefix("+") {
                return ExtensionStatus(registered: true, enabled: true, rawDetail: trimmed)
            }
            if trimmed.hasPrefix("-") || trimmed.hasPrefix("!") {
                return ExtensionStatus(registered: true, enabled: false, rawDetail: trimmed)
            }
            return ExtensionStatus(registered: true, enabled: false, rawDetail: trimmed)
        }
        return ExtensionStatus(registered: false, enabled: false, rawDetail: "")
    } catch {
        return ExtensionStatus(registered: false, enabled: false, rawDetail: error.localizedDescription)
    }
}

private func openQuickLookSettings() {
    let candidates = [
        "x-apple.systempreferences:com.apple.LoginItems-Settings.extension",
        "x-apple.systempreferences:com.apple.ExtensionsPreferences",
        "x-apple.systempreferences:",
    ]
    for raw in candidates {
        if let url = URL(string: raw), NSWorkspace.shared.open(url) {
            return
        }
    }
}

private struct ContentView: View {
    @State private var theme = QuickLookSettingsStore.loadTheme(from: QuickLookSettingsStore.hostAppSettingsURL())
    @State private var status = queryExtensionStatus()

    private var appVersion: String {
        Bundle.main.object(forInfoDictionaryKey: "CFBundleShortVersionString") as? String ?? "—"
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 16) {
            HStack(spacing: 14) {
                Image(nsImage: NSApp.applicationIconImage)
                    .resizable()
                    .frame(width: 56, height: 56)
                VStack(alignment: .leading, spacing: 4) {
                    Text("mhtml Quick Look")
                        .font(.title2.weight(.semibold))
                    Text("版本 \(appVersion)")
                        .font(.subheadline)
                        .foregroundStyle(.secondary)
                }
            }

            Divider()

            Grid(alignment: .leading, horizontalSpacing: 14, verticalSpacing: 8) {
                GridRow {
                    Text("延伸功能狀態")
                        .foregroundStyle(.secondary)
                    HStack(spacing: 6) {
                        Circle()
                            .fill(status.color)
                            .frame(width: 8, height: 8)
                        Text(status.label)
                            .fontWeight(.medium)
                    }
                }
                GridRow {
                    Text("目前同步主題")
                        .foregroundStyle(.secondary)
                    Text(theme)
                        .font(.system(.body, design: .monospaced))
                }
                GridRow {
                    Text("預設開啟程式")
                        .foregroundStyle(.secondary)
                    Text("保留原有設定不變")
                }
            }

            Text("在 Finder 選取 .md 檔案按空白鍵即可預覽。\n若尚未啟用，請到「系統設定 → 一般 → 登入項目與延伸功能 → 快速查看」開啟 mhtml Quick Look。")
                .font(.callout)
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)

            VStack(alignment: .leading, spacing: 4) {
                Text("常用 CLI 指令")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(.secondary)
                Text("mhtml config theme airmail\nmhtml quicklook-status")
                    .font(.system(.caption, design: .monospaced))
                    .fixedSize(horizontal: false, vertical: true)
                    .padding(8)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(Color(nsColor: .textBackgroundColor))
                    .cornerRadius(6)
                    .overlay(
                        RoundedRectangle(cornerRadius: 6)
                            .stroke(Color.primary.opacity(0.1), lineWidth: 1)
                    )
            }

            Spacer(minLength: 0)

            HStack {
                Button("重新整理狀態") {
                    refresh()
                }
                Spacer()
                Button("開啟系統設定") {
                    openQuickLookSettings()
                }
                .buttonStyle(.borderedProminent)
            }
        }
        .padding(20)
        .frame(width: 460, height: 410)
        .onAppear(perform: refresh)
    }

    private func refresh() {
        theme = QuickLookSettingsStore.loadTheme(from: QuickLookSettingsStore.hostAppSettingsURL())
        status = queryExtensionStatus()
    }
}

@main
struct MhtmlQuickLookApp: App {
    @NSApplicationDelegateAdaptor(AppDelegate.self) private var appDelegate

    var body: some Scene {
        Window("mhtml Quick Look", id: "main") {
            ContentView()
        }
        .windowResizability(.contentSize)
    }
}
