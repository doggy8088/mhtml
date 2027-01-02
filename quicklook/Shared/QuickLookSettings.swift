import Foundation

enum QuickLookConstants {
    static let hostBundleID = "com.doggy8088.mhtml.quicklook"
    static let extensionBundleID = "com.doggy8088.mhtml.quicklook.preview"
    static let builtInThemes: Set<String> = [
        "auto",
        "light",
        "dark",
        "airmail",
        "majolica",
        "night-market",
    ]
    static let defaultTheme = "auto"
    static let maxRenderBytes = 5 * 1024 * 1024
    static let largeFilePreviewBytes = 256 * 1024
}

struct QuickLookSettings: Codable {
    var theme: String
}

enum QuickLookSettingsStore {
    static func extensionSettingsURL() -> URL? {
        FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)
            .first?
            .appendingPathComponent("mhtml-quicklook", isDirectory: true)
            .appendingPathComponent("settings.json")
    }

    static func hostAppSettingsURL() -> URL {
        FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent("Library/Containers", isDirectory: true)
            .appendingPathComponent(QuickLookConstants.extensionBundleID, isDirectory: true)
            .appendingPathComponent("Data/Library/Application Support/mhtml-quicklook", isDirectory: true)
            .appendingPathComponent("settings.json")
    }

    static func normalizeTheme(_ raw: String?) -> String {
        guard let trimmed = raw?.trimmingCharacters(in: .whitespacesAndNewlines),
              QuickLookConstants.builtInThemes.contains(trimmed) else {
            return QuickLookConstants.defaultTheme
        }
        return trimmed
    }

    static func loadTheme(from url: URL?) -> String {
        guard let url,
              let data = try? Data(contentsOf: url),
              let settings = try? JSONDecoder().decode(QuickLookSettings.self, from: data) else {
            return QuickLookConstants.defaultTheme
        }
        return normalizeTheme(settings.theme)
    }
}
