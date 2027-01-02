import Cocoa
import MhtmlQuickLookFFI
import OSLog
import QuickLookUI
import Security
import WebKit

private struct RenderError: Error {
    let message: String
}

private final class WeakScriptMessageHandler: NSObject, WKScriptMessageHandler {
    private weak var target: WKScriptMessageHandler?

    init(_ target: WKScriptMessageHandler) {
        self.target = target
    }

    func userContentController(_ userContentController: WKUserContentController, didReceive message: WKScriptMessage) {
        target?.userContentController(userContentController, didReceive: message)
    }
}

final class PreviewViewController: NSViewController, QLPreviewingController, WKNavigationDelegate, WKScriptMessageHandler {
    private let logger = Logger(subsystem: QuickLookConstants.extensionBundleID, category: "preview")
    private var webView: WKWebView!
    private var activeRequestID: UInt64 = 0
    private var completionHandler: ((Error?) -> Void)?
    private var currentUsesMermaid = false
    private var currentBaseDirectoryURL: URL?
    private var mermaidReadyTimeout: DispatchWorkItem?
    private var contentRuleList: WKContentRuleList?
    private var ruleListAttempted = false
    private var ruleListReady = false
    private var pendingLoad: (() -> Void)?

    override func loadView() {
        let controller = WKUserContentController()
        let proxy = WeakScriptMessageHandler(self)
        controller.add(proxy, name: "mhtmlCopy")
        controller.add(proxy, name: "mhtmlReady")

        let configuration = WKWebViewConfiguration()
        configuration.userContentController = controller
        configuration.websiteDataStore = .nonPersistent()

        let view = WKWebView(frame: .zero, configuration: configuration)
        view.navigationDelegate = self
        view.appearance = nil
        view.setValue(false, forKey: "drawsBackground")
        self.webView = view
        self.view = view

        installRemoteBlockRuleList()
    }

    deinit {
        mermaidReadyTimeout?.cancel()
        webView?.configuration.userContentController.removeScriptMessageHandler(forName: "mhtmlCopy")
        webView?.configuration.userContentController.removeScriptMessageHandler(forName: "mhtmlReady")
    }

    private func installRemoteBlockRuleList(completion: (() -> Void)? = nil) {
        if ruleListReady {
            if let ruleList = contentRuleList {
                webView.configuration.userContentController.add(ruleList)
            }
            completion?()
            return
        }
        if let completion {
            pendingLoad = completion
        }
        if ruleListAttempted {
            return
        }
        ruleListAttempted = true

        let rules = """
        [
          {
            "trigger": {
              "url-filter": "^https?://.*"
            },
            "action": { "type": "block" }
          }
        ]
        """
        WKContentRuleListStore.default().compileContentRuleList(
            forIdentifier: "com.doggy8088.mhtml.quicklook.block-remote",
            encodedContentRuleList: rules
        ) { [weak self] list, error in
            DispatchQueue.main.async {
                guard let self else { return }
                if let error {
                    self.logger.error("Failed to compile content rule list: \(error.localizedDescription, privacy: .public)")
                } else if let list {
                    self.contentRuleList = list
                    self.webView.configuration.userContentController.add(list)
                }
                self.ruleListReady = true
                let loadAction = self.pendingLoad
                self.pendingLoad = nil
                loadAction?()
            }
        }
    }

    func preparePreviewOfFile(at url: URL, completionHandler handler: @escaping (Error?) -> Void) {
        if Thread.isMainThread {
            startPreview(at: url, completionHandler: handler)
        } else {
            DispatchQueue.main.async { [weak self] in
                guard let self else {
                    handler(nil)
                    return
                }
                self.startPreview(at: url, completionHandler: handler)
            }
        }
    }

    private func startPreview(at url: URL, completionHandler handler: @escaping (Error?) -> Void) {
        activeRequestID &+= 1
        let requestID = activeRequestID

        finishPendingCompletion(with: nil)
        webView.stopLoading()

        completionHandler = handler
        currentUsesMermaid = false
        currentBaseDirectoryURL = url.deletingLastPathComponent()

        let theme = QuickLookSettingsStore.loadTheme(from: QuickLookSettingsStore.extensionSettingsURL())
        logger.info("Preview requested bundle=\(QuickLookConstants.extensionBundleID, privacy: .public) theme=\(theme, privacy: .public) file=\(url.lastPathComponent, privacy: .private)")

        do {
            let values = try url.resourceValues(forKeys: [.fileSizeKey, .isRegularFileKey])
            if let isRegularFile = values.isRegularFile, !isRegularFile {
                throw NSError(
                    domain: NSCocoaErrorDomain,
                    code: NSFileReadUnknownError,
                    userInfo: [NSLocalizedDescriptionKey: "Selected item is not a regular Markdown file."]
                )
            }

            let fileSize = values.fileSize ?? 0
            if fileSize > QuickLookConstants.maxRenderBytes {
                let previewText = try readPrefixText(from: url, maxBytes: QuickLookConstants.largeFilePreviewBytes)
                let html = makePlainTextHTML(
                    title: url.lastPathComponent,
                    banner: "檔案超過 5 MB（目前 \(formatBytes(fileSize))），為避免影響 Finder 預覽效能，改以純文字顯示前 256 KB。",
                    body: previewText
                )
                logger.info("Large file fallback bundle=\(QuickLookConstants.extensionBundleID, privacy: .public) size=\(fileSize, privacy: .public)")
                load(html: html, baseURL: nil, requestID: requestID)
                return
            }

            let data = try Data(contentsOf: url)
            let nonce = makeNonce()
            let fallbackTitle = url.deletingPathExtension().lastPathComponent
            let baseURL = url.deletingLastPathComponent()

            let rendered = renderMarkdown(
                data: data,
                theme: theme,
                fallbackTitle: fallbackTitle,
                baseURL: baseURL.absoluteString,
                nonce: nonce
            )

            switch rendered {
            case let .success((html, usesMermaid)):
                currentUsesMermaid = usesMermaid
                load(html: html, baseURL: baseURL, requestID: requestID)
            case let .failure(renderError):
                logger.error("Render failed bundle=\(QuickLookConstants.extensionBundleID, privacy: .public) error=\(renderError.message, privacy: .public)")
                let text = String(decoding: data, as: UTF8.self)
                let html = makePlainTextHTML(
                    title: url.lastPathComponent,
                    banner: "mhtml 排版轉換失敗，已改以純文字顯示原文。",
                    body: text
                )
                load(html: html, baseURL: nil, requestID: requestID)
            }
        } catch {
            logger.error("Read failed bundle=\(QuickLookConstants.extensionBundleID, privacy: .public) error=\(error.localizedDescription, privacy: .public)")
            finishPendingCompletion(with: error)
        }
    }

    private func load(html: String, baseURL: URL?, requestID: UInt64) {
        let performLoad = { [weak self] in
            guard let self, self.activeRequestID == requestID else { return }
            self.webView.loadHTMLString(html, baseURL: baseURL)
        }
        if ruleListReady {
            performLoad()
        } else {
            installRemoteBlockRuleList(completion: performLoad)
        }
    }

    private func renderMarkdown(
        data: Data,
        theme: String,
        fallbackTitle: String,
        baseURL: String,
        nonce: String
    ) -> Result<(String, Bool), RenderError> {
        let result: MhtmlQuickLookResult = theme.withCString { themePtr in
            fallbackTitle.withCString { titlePtr in
                baseURL.withCString { basePtr in
                    nonce.withCString { noncePtr in
                        data.withUnsafeBytes { rawBuffer in
                            let ptr = rawBuffer.bindMemory(to: UInt8.self).baseAddress
                            return mhtml_quicklook_render(ptr, data.count, themePtr, titlePtr, basePtr, noncePtr)
                        }
                    }
                }
            }
        }
        defer { mhtml_quicklook_free_result(result) }

        if let htmlPtr = result.html {
            return .success((String(cString: htmlPtr), result.uses_mermaid))
        }
        let message = result.error.map { String(cString: $0) } ?? "Unknown rendering error"
        return .failure(RenderError(message: message))
    }

    private func readPrefixText(from url: URL, maxBytes: Int) throws -> String {
        let handle = try FileHandle(forReadingFrom: url)
        defer { try? handle.close() }
        let chunk = try handle.read(upToCount: maxBytes) ?? Data()
        return String(decoding: chunk, as: UTF8.self)
    }

    private func makeNonce() -> String {
        var bytes = [UInt8](repeating: 0, count: 16)
        _ = SecRandomCopyBytes(kSecRandomDefault, bytes.count, &bytes)
        return bytes.map { String(format: "%02x", $0) }.joined()
    }

    private func formatBytes(_ bytes: Int) -> String {
        let formatter = ByteCountFormatter()
        formatter.countStyle = .file
        return formatter.string(fromByteCount: Int64(bytes))
    }

    private func escapeHTML(_ text: String) -> String {
        text
            .replacingOccurrences(of: "&", with: "&amp;")
            .replacingOccurrences(of: "<", with: "&lt;")
            .replacingOccurrences(of: ">", with: "&gt;")
            .replacingOccurrences(of: "\"", with: "&quot;")
    }

    private func makePlainTextHTML(title: String, banner: String, body: String) -> String {
        let escapedTitle = escapeHTML(title)
        let escapedBanner = escapeHTML(banner)
        let escapedBody = escapeHTML(body)
        return """
        <!doctype html>
        <html lang="zh-Hant">
        <head>
        <meta charset="utf-8">
        <meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline';">
        <title>\(escapedTitle)</title>
        <style>
          :root { color-scheme: light dark; }
          body { margin: 0; padding: 20px; font: 13px/1.6 ui-monospace, "SF Mono", Menlo, monospace; background: Canvas; color: CanvasText; }
          .banner { margin-bottom: 16px; padding: 10px 12px; border: 1px solid color-mix(in srgb, CanvasText 20%, transparent); border-radius: 6px; font-family: -apple-system, BlinkMacSystemFont, "PingFang TC", sans-serif; }
          pre { margin: 0; white-space: pre-wrap; word-break: break-word; }
        </style>
        </head>
        <body>
        <div class="banner">\(escapedBanner)</div>
        <pre>\(escapedBody)</pre>
        </body>
        </html>
        """
    }

    private func finishPendingCompletion(with error: Error?) {
        mermaidReadyTimeout?.cancel()
        mermaidReadyTimeout = nil
        guard let handler = completionHandler else { return }
        completionHandler = nil
        handler(error)
    }

    // MARK: - WKNavigationDelegate

    func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) {
        if currentUsesMermaid && completionHandler != nil {
            let work = DispatchWorkItem { [weak self] in
                guard let self else { return }
                self.logger.info("Preview completed (mermaid timeout fallback) bundle=\(QuickLookConstants.extensionBundleID, privacy: .public)")
                self.finishPendingCompletion(with: nil)
            }
            mermaidReadyTimeout = work
            DispatchQueue.main.asyncAfter(deadline: .now() + 1.5, execute: work)
            return
        }
        logger.info("Preview completed bundle=\(QuickLookConstants.extensionBundleID, privacy: .public)")
        finishPendingCompletion(with: nil)
    }

    func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) {
        let nsError = error as NSError
        if nsError.domain == NSURLErrorDomain && nsError.code == NSURLErrorCancelled {
            return
        }
        logger.error("Navigation failed bundle=\(QuickLookConstants.extensionBundleID, privacy: .public) error=\(error.localizedDescription, privacy: .public)")
        finishPendingCompletion(with: error)
    }

    func webView(_ webView: WKWebView, didFailProvisionalNavigation navigation: WKNavigation!, withError error: Error) {
        let nsError = error as NSError
        if nsError.domain == NSURLErrorDomain && nsError.code == NSURLErrorCancelled {
            return
        }
        logger.error("Provisional navigation failed bundle=\(QuickLookConstants.extensionBundleID, privacy: .public) error=\(error.localizedDescription, privacy: .public)")
        finishPendingCompletion(with: error)
    }

    func webView(
        _ webView: WKWebView,
        decidePolicyFor navigationAction: WKNavigationAction,
        decisionHandler: @escaping (WKNavigationActionPolicy) -> Void
    ) {
        guard let url = navigationAction.request.url else {
            decisionHandler(.cancel)
            return
        }

        let scheme = url.scheme?.lowercased() ?? ""
        if navigationAction.navigationType == .linkActivated {
            if scheme == "http" || scheme == "https" {
                NSWorkspace.shared.open(url)
                decisionHandler(.cancel)
                return
            }
            if url.fragment != nil && (scheme == "file" || scheme == "about" || scheme.isEmpty) {
                decisionHandler(.allow)
                return
            }
            decisionHandler(.cancel)
            return
        }

        if scheme == "about" || scheme == "data" {
            decisionHandler(.allow)
            return
        }
        if scheme == "file" {
            if let baseDir = currentBaseDirectoryURL?.standardizedFileURL.path,
               url.standardizedFileURL.path.hasPrefix(baseDir) {
                decisionHandler(.allow)
                return
            }
            decisionHandler(.cancel)
            return
        }
        decisionHandler(.cancel)
    }

    // MARK: - WKScriptMessageHandler

    func userContentController(_ userContentController: WKUserContentController, didReceive message: WKScriptMessage) {
        switch message.name {
        case "mhtmlCopy":
            if let text = message.body as? String {
                NSPasteboard.general.clearContents()
                NSPasteboard.general.setString(text, forType: .string)
            }
        case "mhtmlReady":
            if currentUsesMermaid && completionHandler != nil {
                logger.info("Preview completed (mermaid ready) bundle=\(QuickLookConstants.extensionBundleID, privacy: .public)")
                finishPendingCompletion(with: nil)
            }
        default:
            break
        }
    }
}
