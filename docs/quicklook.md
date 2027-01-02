# mhtml 的 macOS Quick Look 擴充功能與 CLI 安裝

**狀態：已實作並於 macOS 26.6.2（arm64）完成實機簽署、公證、安裝、預覽與解除安裝驗收。**（尚未 bump 版本或發布 GitHub Release tag；目前版本維持 `0.8.0`。）

使用者安裝 mhtml 後，執行一次 `mhtml install-quicklook`，就能在 Finder 選取 Markdown 檔案、按空白鍵，直接閱讀 mhtml 排版的內容。預覽不開啟瀏覽器，雙擊檔案仍使用原本的預設程式。

一般使用者不需要下載原始碼、安裝 Rust 或 Xcode，也不需要執行 Makefile。Quick Look 是 macOS 的選用功能，既有 CLI 維持單一執行檔的發行方式。

官網介紹頁（雙語）：

- 正體中文：`/quicklook/`（原始檔 [site/src/quicklook.html](../site/src/quicklook.html)、[site/locales/zh-TW.mjs](../site/locales/zh-TW.mjs)）
- 英文：`/en/quicklook/`（[site/locales/en.mjs](../site/locales/en.mjs)）

* * *

## 使用者操作

### 方式一：通用 `.pkg` 安裝包（推薦，免 `sudo`）

在 macOS 13+（Apple Silicon 與 Intel 合一）下載並雙擊 `mhtml-macos-universal.pkg`（或執行 `installer -pkg mhtml-macos-universal.pkg -target CurrentUserHomeDirectory`），不需要系統管理員密碼即可一次安裝：

| 元件 | 安裝位置 | 安裝後處理 |
|---|---|---|
| `mhtml` CLI（Universal） | `~/.local/bin/mhtml` | 若 `~/.zprofile` 與 `~/.zshrc` 均未包含 `.local/bin`，才在 `~/.zprofile` 補上 `PATH` 設定。 |
| `mhtml Quick Look.app`（Universal，含 `.appex`） | `~/Applications/mhtml Quick Look.app` | 自動同步內建主題至容器 `settings.json`，註冊並啟用 Quick Look 擴充功能。 |

`distribution.xml` 提供兩個預設勾選的可選元件（`mhtml CLI` 與 `mhtml Quick Look`），可依需求取消其中一項。

### 方式二：透過 CLI 分開安裝

以 npm 安裝為例，首次安裝時執行以下命令。

```sh
npm install -g mhtml-cli
mhtml install-quicklook
```

更新 CLI 後，再次執行安裝命令，讓擴充功能與 CLI 的版本一致。

```sh
npm update -g mhtml-cli
mhtml install-quicklook
```

| 命令 | 實際行為 |
|---|---|
| `mhtml install-quicklook [--from <PATH>] [--force]` | 安裝或更新擴充功能、同步內建主題，並回報註冊與啟用狀態。`--from` 供本機安裝測試或離線套件使用，`--force` 強制重裝同版本。 |
| `mhtml quicklook-status` | 顯示安裝位置、Bundle ID、已安裝版本、CLI 版本（是否一致）、設定與已同步主題，以及註冊與啟用狀態（macOS 查詢成功固定回傳 exit 0）。 |
| `mhtml uninstall-quicklook` | 解除註冊並移除 mhtml 的 Quick Look App，保留 CLI 和使用者設定。 |

在 Linux 或 Windows 執行這三個命令時，說明僅支援 macOS，並以非零狀態碼結束。

* * *

## 預覽器設計

在專案根目錄新增 `quicklook/`，以 XcodeGen（[quicklook/project.yml](../quicklook/project.yml)）維護 macOS 宿主 App、Quick Look 擴充功能與 Rust C-ABI 橋接程式（產生的 `quicklook/MhtmlQuickLook.xcodeproj` 一併納入版控，CI 免裝 `xcodegen`）。最低支援 **macOS 13.0**（Apple Silicon 與 Intel）。

| 項目 | 實作值 |
|---|---|
| 安裝位置 | `~/Applications/mhtml Quick Look.app` |
| 宿主 App Bundle ID | `com.doggy8088.mhtml.quicklook` |
| 擴充功能 Bundle ID | `com.doggy8088.mhtml.quicklook.preview` |
| 匯入型別宣告（UTI） | `UTImportedTypeDeclarations` 將 `.md`、`.markdown`、`.mdown`、`.mkd`、`.mkdn` 對應至 `net.daringfireball.markdown`（不含 `.mdx`；不宣告 `CFBundleDocumentTypes`） |
| 擴充功能接受類型 | `net.daringfireball.markdown`、`public.markdown`、`net.ia.markdown` |
| 原生介面 | Swift、SwiftUI（宿主 App 狀態視窗）、QuickLookUI、WKWebView |
| 渲染引擎 | `quicklook/ffi` 將 `mhtml`（`default-features = false`）編譯為靜態函式庫 `libmhtml_quicklook_ffi.a`，透過 C ABI 供 Swift 呼叫 |
| 宿主 App 體驗 | 輕量 SwiftUI 單一視窗（關閉視窗即結束、不常駐系統列），顯示版本、同步主題、即時 `pluginkit` 狀態與「開啟系統設定」按鈕 |

### 從檔案到預覽畫面

1. Swift 的 `QLPreviewingController` 接收 Finder 提供的檔案 URL，檢查可讀性與檔案大小；超過 **5 MB** 時改以安全純文字顯示前 256 KB 並提示原因，避免卡住 Finder。
2. 使用 [mhtml 函式庫](../src/lib.rs) 的 `to_html` 產生完整 HTML（停用 `cli` feature，強制 `unsafe_html: false`）。
3. 在 `WKWebView` 顯示 HTML，保留程式碼語法上色與複製（轉交原生 `NSPasteboard`）、表格排序／篩選、數學公式（MathML）、Mermaid（Ondine WASM）、繁體中文排版與自適應版面；點擊外部 `http(s)` 連結交由系統預設瀏覽器開啟，頁內 `#anchor` 正常捲動。
4. 若轉換失敗但仍可讀取原文，降級顯示跳脫後純文字。若無法讀取檔案，回報預覽錯誤。

### 主題與內容安全

- 執行 `mhtml install-quicklook` 或預設設定檔的 `mhtml config theme <主題>`（含 `--unset theme`）時，自動將內建主題（`auto`、`light`、`dark`、`airmail`、`majolica`、`night-market`）同步寫入擴充功能沙盒容器的 `~/Library/Containers/com.doggy8088.mhtml.quicklook.preview/Data/Library/Application Support/mhtml-quicklook/settings.json`。未指定或為自訂主題時回退 `auto`。
- 保留 `ammonia` HTML 清理機制，禁止文件自行執行任意 JavaScript；嚴格 CSP 搭配每次預覽隨機 128-bit nonce，僅允許 mhtml 內建的排版與 Mermaid 程式碼執行。
- `WKWebView` 沙盒行程（`WebContent`）需要 `com.apple.security.network.client` 才能啟動 XPC；外部資源載入仍由嚴格 CSP（`default-src 'none'; connect-src 'none'; img-src data: file:; font-src data:; frame-src 'none'; media-src 'none'; object-src 'none'`）、`WKContentRuleList`（封鎖 `^https?://.*`）與 `WKNavigationDelegate` 三層完全阻擋。

* * *

## CLI 安裝與更新流程

在 [CLI 定義](../src/cli.rs) 新增三個子命令，由 [命令入口](../src/main.rs) 在讀取 Markdown 輸入前分派處理，核心邏輯位於 [src/quicklook.rs](../src/quicklook.rs)。全程僅呼叫 macOS 基礎系統工具（`curl`、`shasum`、`ditto`、`codesign`、`plutil`、`pluginkit`、`qlmanage`、`lsregister`），**不依賴 `xcrun`**，且**未新增任何 Rust crate 相依**。

1. 辨識 Apple Silicon 或 Intel，依 CLI 版本及架構選取對應的 [GitHub Release](https://github.com/doggy8088/mhtml/releases)（支援 `MHTML_DOWNLOAD_BASE` 鏡像／測試覆寫）。若已安裝相同版本，略過下載與替換，仍同步主題並檢查啟用狀態。
2. 將安裝包與 SHA-256 校驗檔下載至 RAII 暫存目錄。找不到相符版本時明確顯示版本和架構，不自動改裝其他版本。
3. 比對 SHA-256，解壓縮後驗證宿主 App 與擴充功能的簽章、Team ID `XKF69LC6US`、預期簽署者 `Developer ID Application: Duotify Inc. (XKF69LC6US)`、Hardened Runtime、Bundle ID 及版本（僅 `--from` 搭配 `MHTML_QUICKLOOK_ALLOW_DEV_SIGNING=1` 時放寬本機開發簽章）。
4. 在使用者的 `~/Applications/` 安裝 App，不使用 `sudo`。更新前確認舊 App 屬於 mhtml 並保留備份。
5. 向 macOS 執行 `lsregister -f`、`pluginkit -a`、嘗試 `pluginkit -e use`、`qlmanage -r`，並輪詢 `pluginkit` 確認註冊狀態；若需要手動啟用，顯示系統設定操作指引，區分已安裝與已啟用。
6. 若替換或註冊失敗，自動還原先前可用的版本與註冊狀態，清理暫存檔並回報錯誤。

解除安裝時先核對路徑與 Bundle ID，只移除本專案的 App，解除註冊並刷新快取，保留其他預覽器與 Markdown 雙擊設定。

* * *

## 開發與發行

在 [Makefile](../Makefile) 加入以下開發命令，與 CLI 共用安裝、驗證與還原邏輯。

| 命令 | 用途 |
|---|---|
| `make quicklook` | 建置目前 Mac 架構的宿主 App 與擴充功能（自動優先偵測 Apple Development 憑證）。 |
| `make quicklook-install` | 建置、開發簽署，並透過 `mhtml install-quicklook --from ... --force` 安裝與註冊本機版本。 |
| `make quicklook-uninstall` | 解除註冊並移除本機安裝。 |
| `make quicklook-status` | 查詢安裝、版本、主題及啟用狀態。 |
| `make quicklook-package` | 建置、Developer ID 簽署、Apple 公證、staple 並封裝指定架構 ZIP 與 `.sha256`。 |
| `make macos-pkg` | 建置 `arm64` + `x86_64` Universal CLI 與 Quick Look App、簽署（`Developer ID Application` + `Developer ID Installer`）、Apple 公證、staple 並封裝 `quicklook/dist/mhtml-macos-universal.pkg` 與 `.sha256`。 |

GitHub Actions：

- [.github/workflows/ci.yml](../.github/workflows/ci.yml)：`quicklook` 工作（`macos-latest`）驗證 `quicklook/ffi` 的 `fmt`/`clippy`/`test`、`./quicklook/scripts/test-pkg-scripts.sh`、ad-hoc 建置，以及 `./quicklook/scripts/package-pkg.sh --unsigned` 通用 `.pkg` 建置。
- [.github/workflows/release.yml](../.github/workflows/release.yml)：除了 `build-quicklook` 雙架構 ZIP 工作外，新增 `build-macos-pkg` 工作建置 `mhtml-macos-universal.pkg` 與 `.sha256`；若 10 組 Apple Secrets 缺少任一項，直接讓發行流程失敗。
- `doggy8088/mhtml` 已完成 10 組 GitHub Actions Secrets 設定：
  - App 簽署與公證（7 組）：`APPLE_DEVELOPER_ID_P12_BASE64`、`APPLE_DEVELOPER_ID_P12_PASSWORD`、`APPLE_DEVELOPER_ID_IDENTITY`、`APPLE_TEAM_ID`、`APPLE_NOTARY_KEY_P8_BASE64`、`APPLE_NOTARY_KEY_ID`、`APPLE_NOTARY_ISSUER_ID`。
  - Installer 簽署（3 組，憑證 `Developer ID Installer: Duotify Inc. (XKF69LC6US)` 到期日 `2027-11-13`）：`APPLE_DEVELOPER_ID_INSTALLER_P12_BASE64`、`APPLE_DEVELOPER_ID_INSTALLER_P12_PASSWORD`、`APPLE_DEVELOPER_ID_INSTALLER_IDENTITY`。

```text
mhtml-quicklook-darwin-arm64.zip
mhtml-quicklook-darwin-arm64.zip.sha256
mhtml-quicklook-darwin-x64.zip
mhtml-quicklook-darwin-x64.zip.sha256
mhtml-macos-universal.pkg
mhtml-macos-universal.pkg.sha256
```

* * *

## 驗收清單

- [x] Apple Silicon（`arm64`）與 Intel（`x64`）雙架構 ZIP 以及 Universal `.pkg` 安裝包（`mhtml-macos-universal.pkg`）皆完成 Developer ID 簽署、Apple 公證（`Accepted`）、staple、`spctl`（`source=Notarized Developer ID`）與 SHA-256 校驗打包。
- [x] 無 `sudo` 以 `installer -verboseR -pkg quicklook/dist/mhtml-macos-universal.pkg -target CurrentUserHomeDirectory` 完成首次乾淨安裝與重複安裝 idempotency 驗證（`~/.local/bin/mhtml` 與 `~/Applications/mhtml Quick Look.app` 皆含 `x86_64 arm64`、`~/.zprofile` SHA-256 未變動、`Registered: yes`、`Enabled: yes`、`qlmanage -p` 顯示 `theme=airmail` 與 `mermaid ready`）。
- [x] 透過本機 HTTP 伺服器模擬 GitHub Release，僅使用 CLI（不靠 Xcode／`xcrun`）完成下載、SHA-256、Developer ID 簽章驗證、安裝與註冊。
- [x] Apple Silicon 與 Intel 均對應正確版本及架構的安裝包（單元測試＋雙架構產物驗證）。
- [x] 全新安裝、同版本重裝（略過下載）、`mhtml config theme` 即時同步與解除安裝後，狀態查詢均符合實際情況。
- [x] 模擬下載 404、SHA-256 錯誤、Bundle ID 不符及註冊失敗（`mock pluginkit`），確認原有版本完整還原保留。
- [x] 實機 `qlmanage -p` 驗證 [examples/example.md](../examples/example.md)，確認統一系統日誌紀錄 `com.doggy8088.mhtml.quicklook.preview`，且 `airmail` 主題、程式碼上色、引用、行內樣式與 Mermaid（`mermaid ready`）於約 276–334 ms 內完成渲染。
- [x] 驗證空白文件（0 bytes，126 ms）、大型文件（5.3 MB，138 ms 降級顯示前 256 KB 純文字與警告提示）。
- [x] 確認文件內 `<script>` 與 `onerror` 不執行、遠端 `https://` 圖片遭阻擋並保留替代文字。
- [x] 確認宿主 App 未宣告 `CFBundleDocumentTypes`，雙擊 `.md` 預設開啟程式未變動，解除安裝後已從 `pluginkit` 移除。
- [x] 執行 `make check`、`cargo check --no-default-features`、`cargo doc`、`quicklook/ffi` 檢查與 `make site-test`。
- [ ] 在完全無 Xcode / Rust 的乾淨 macOS 實機（含 Intel Mac）手動驗收下載與系統深淺色切換（待首個含 Quick Look 資產的 Release tag 發布後進行）。

### 實機確認結果（macOS 26.6.2, arm64）

1. **Developer ID 憑證與 Apple 公證**：兩項架構皆通過 `notarytool`（`Accepted`）、`stapler validate` 與 Gatekeeper（`source=Notarized Developer ID`）。
2. **`WKWebView` 沙盒需求**：macOS 26.6.2 上若 `.appex` 缺少 `com.apple.security.network.client`，`WebContent` XPC 行程會無法啟動（`errno=34` / `reason=Crash`）；加入該 entitlement 後 `WebContent` 正常啟動並成功執行內嵌 Ondine WASM（Mermaid），所有外部網路仍由 CSP、`WKContentRuleList` 與 `WKNavigationDelegate` 三層完全阻擋。
3. **擴充功能自動啟用與容器設定同步**：安裝並執行 `lsregister -f` + `pluginkit -a` + `pluginkit -e use` 後，macOS 26.6.2 直接顯示為 `+`（已註冊並啟用），且沙盒內 `.appex` 可直接讀取 CLI 寫入容器內的 `settings.json`（實測 `airmail` 與 `auto` 切換即時生效）。
4. **相鄰圖片沙盒存取範圍**：實測 macOS 26.6.2 Quick Look 沙盒僅授與單一 `.md` 檔案的讀取權限，不允許讀取同資料夾的相鄰圖片（`local.png` 顯示破圖圖示）；此為 macOS 沙盒預期行為。
5. **XcodeGen 陷阱**：`project.yml` 的 `info` 與 `entitlements` 必須完整寫入 `properties`，否則 `xcodegen generate` 會將既有 `Info.plist` 重置為 `1.0` 且清空 `.entitlements`。已在 `quicklook/scripts/build.sh` 加入簽署前 plist 與簽署後 `app-sandbox` entitlement 防護檢查。
6. **Universal `.pkg` 與 `PackageKit` 註冊時序**：`mhtml-macos-universal.pkg`（約 17 MB，公證 ID `43c34274-204a-45c2-ad18-6da20695d2fb`）已通過 `pkgutil --check-signature`、`stapler validate` 與 `spctl -a -vvv -t install`。實測 macOS 26.6.2 在 `postinstall` 結束後才執行 `PackageKit: Registered bundle`，會重置 `pluginkit` 對內嵌 `.appex` 的紀錄（執行 `lsregister -f` 亦同）；因此 [quicklook/pkg/scripts/quicklook/postinstall](../quicklook/pkg/scripts/quicklook/postinstall) 在同步註冊後會以 `nohup` 於 2 秒與 5 秒非同步檢查，若 `pluginkit` 未列出延伸功能則自動補註冊與啟用。
