# mhtml 瀏覽器擴充功能

在 GitHub 或 Gist 開啟 Markdown，按 Raw 左邊的「美化版」，即可在新分頁閱讀、查看原文或下載單一 HTML 檔案。**轉換在瀏覽器內完成**，與網站共用 [mhtml 的 WebAssembly 版本](../site/wasm/src/lib.rs)。

<img src="../docs/extension-gist.png" width="195" alt="Gist 檔案工具列，左邊是美化版，右邊是 Raw">

![偏好設定和主題即時預覽](../docs/extension-options.png)

* * *

## 建置

開發環境使用 [Rust 與 rustup](https://rustup.rs/)、Node.js 22 以上、npm 和 Make。在專案根目錄執行下列指令。第一次建置需要下載相依套件。

```sh
rustup target add wasm32-unknown-unknown
make extensions
```

[Makefile](../Makefile) 安裝鎖定版本的建置工具並編譯 WebAssembly。[建置程式](build.mjs) 讀取 [Cargo.toml](../Cargo.toml) 的版本，產生四個可載入的目錄。**請載入對應的建置目錄**，原始碼目錄的 [manifest.json](manifest.json) 是範本。

## 在電腦上試用

| 瀏覽器 | 載入步驟 |
| --- | --- |
| [Chrome](https://developer.chrome.com/docs/extensions/get-started/tutorial/hello-world#load-unpacked) | 開啟 `chrome://extensions`，啟用「開發人員模式」，按「載入未封裝項目」，選取 `extension/dist/chrome/`。 |
| [Edge](https://learn.microsoft.com/en-us/microsoft-edge/extensions-chromium/getting-started/extension-sideloading) | 開啟 `edge://extensions`，啟用「開發人員模式」，按「載入解壓縮」，選取 `extension/dist/edge/`。 |
| [Firefox](https://extensionworkshop.com/documentation/develop/temporary-installation-in-firefox/) | 開啟 `about:debugging#/runtime/this-firefox`，按「載入暫用附加元件」，選取 `extension/dist/firefox/manifest.json`。重新啟動 Firefox 後需再載入。 |
| [Safari](https://developer.apple.com/documentation/safariservices/running-your-safari-web-extension) | 在 macOS 的 Safari 設定中，按「開發者」裡的「Add Temporary Extension…」，完成系統驗證後選取 `extension/dist/safari/`。若看不到開發者頁籤，先在「進階」啟用網頁開發者功能。結束 Safari 或經過 24 小時後需再載入。 |

1. 允許擴充功能存取要閱讀的網站，重新整理安裝前已開啟的分頁。
2. 開啟 [mhtml 的 README](https://github.com/doggy8088/mhtml/blob/main/README.md)，按「美化版」。也可使用有 Markdown 檔案的 Gist，每個檔案各有一個按鈕。
3. 按瀏覽器工具列的 mhtml 圖示或閱讀器的「偏好設定」。勾選「自動將原生 Markdown 轉成 mhtml 版本」，再開啟 [README 原始檔](https://raw.githubusercontent.com/doggy8088/mhtml/main/README.md)。
4. 在原始檔分頁按「顯示原文」或「美化版」切換。要匯出 HTML，按「另開閱讀器」再按「下載 HTML」。

若已有本機檔案或文字，在偏好設定按「開啟 Markdown」。貼上原文、選擇檔案或把檔案拖進文字框，視需要填寫文件標題，再按「用閱讀器開啟」。原文欄位也支援 `Ctrl+Enter` 和 `⌘+Enter`。擴充功能只會讀取你提供的內容。若圖片使用相對路徑，請將匯出的 HTML 存到原始檔所在的資料夾，保留原有的圖片目錄結構。

## 快速切換閱讀主題

在[閱讀器](src/reader.html)、[自動排版的原始檔分頁](src/raw.js)或[偏好設定](src/options.html)的即時與放大預覽，使用上方的[主題選單](src/theme-picker.js)。

1. 按目前的主題名稱，直接選擇跟隨系統、淺色、深色、航空信、花磚或夜市。
2. 按名稱兩側的箭頭，依序比較主題。用鍵盤時，按 `Tab` 將焦點移到選單或箭頭，再按 `←` 或 `→`。第一個和最後一個主題會循環切換。

**選擇會自動儲存，並同步到同一瀏覽器設定檔中已開啟的預覽。** 只切換主題時，閱讀器會保留正在閱讀的段落、表格的排序與篩選，以及已繪製的圖表。複製美化版與下載 HTML 會使用目前的主題。

顯示原文時，請先按「美化版」。如果選單顯示「只顯示內容」，請先在偏好設定取消勾選該選項。

## 複製整份文件

在[閱讀器](src/reader.html)或[自動排版的原始檔分頁](src/raw.js)，按上方的「複製」。不需要先選取文字。

| 目前畫面 | 貼到支援 HTML 的編輯器 | 貼到純文字編輯器 |
| --- | --- | --- |
| 美化版 | 排版後的正文，包含標題、連結、表格和程式碼 | 完整 Markdown 原文 |
| 顯示原文 | 純文字 Markdown | 完整 Markdown 原文 |

[美化版](src/clipboard.js)會在同一個剪貼簿項目寫入 `text/html` 與 `text/plain`。HTML 會保留目前的表格排序與篩選結果，排除操作按鈕。純文字一律保留原始標記、換行和完整表格。切到原文後再複製，只會寫入 `text/plain`。貼上時採用的格式與保留的樣式由接收的應用程式決定。

網頁文件中的相對連結和圖片會依來源網址補齊路徑。貼上文字或開啟本機檔案時，瀏覽器沒有提供來源網址。這時 HTML 會保留無法解析的連結文字或圖片替代文字，Markdown 原文仍保留原有路徑。

若希望沿用貼上位置的字型和顏色，可先在偏好設定勾選「只顯示內容」。美化版仍會複製 HTML 結構，略過主題樣式。程式碼區塊內的複製按鈕仍只複製該段程式碼。若原始檔分頁不允許寫入剪貼簿，可按「另開閱讀器」再複製。

## 適用範圍

- [自動排版](src/settings.js) 預設關閉。開啟後，只有 HTTP 或 HTTPS 網址的路徑以 `.md` 結尾，且瀏覽器收到 `text/plain` 或 `text/markdown`，才會在原分頁排版。副檔名不分大小寫，查詢字串與片段不影響判斷。取消勾選會還原原文。
- [GitHub 整合](src/github.js) 支援 Gist 和檔案頁的 Raw 按鈕、儲存庫首頁有 Markdown 原始檔的分頁，以及頁面提供原文的 Issue、留言與 Pull Request 說明。使用站內導覽時會重新檢查按鈕。
- [偏好設定](src/options.html) 提供跟隨系統、淺色、深色、航空信、花磚、夜市六個主題。可切換目錄、自適應排版、互動表格、語法上色、數學公式、Mermaid、智慧標點與純內容模式。進階排版可設定強調色、欄寬、字型、字級、語言及內建樣式。變更會自動儲存，並更新已開啟的閱讀器。
- [閱讀器](src/reader.js) 會顯示 mhtml 偵測到的強調標記警告。匯出的 HTML 內嵌樣式與需要的互動程式。外部圖片仍是連結，離線時可能看不到。瀏覽器版保留原始 HTML 過濾功能，使用內建主題，不讀取本機 CLI 設定檔。
- 若網站直接觸發檔案下載，瀏覽器沒有可供排版的文件。若原始頁面限制圖片、下載或開啟分頁，可用「另開閱讀器」。下載包含相對連結的 HTML 前，請留意 [隱私說明](PRIVACY.md)。

* * *

## 測試與封裝

```sh
make extension-test
cd extension && ./node_modules/.bin/playwright install --no-shell chromium && cd ..
make extension-browser-test
MHTML_CHANNEL=msedge make extension-browser-test
extension/node_modules/.bin/playwright install webkit
node --test extension/test/webkit.mjs
make extension-pack
```

- [單元測試](test) 會檢查網址、偏好設定、四種套件與 WebAssembly 輸出。[瀏覽器測試](test/chromium.mjs) 使用獨立設定檔和模擬網頁，會操作按鈕、切換主題、匯出 CSV 與離線 HTML。測試 Edge 需已安裝 Microsoft Edge。
- [WebKit 測試](test/webkit.mjs) 使用 Safari 套件和本機 WebAssembly，模擬擴充功能 API，檢查切換主題前後的表格操作與文件指令碼限制。實際安裝仍需在 Safari 中驗證。
- 一般測試會攔截剪貼簿寫入並核對格式。若要測試實際貼到文字框與 HTML 編輯器的結果，請在隔離環境執行 `MHTML_TEST_CLIPBOARD=1 make extension-browser-test`。**此測試會覆寫該環境的剪貼簿。**
- `make site-test` 會比對 [WebAssembly 與 CLI 的 HTML](../site/test/converter.test.mjs)。`make check` 執行 Rust、npm 包裝程式與版本腳本的測試。
- `make extension-pack` 會在 `extension/dist/` 產生 `mhtml-chrome.zip`、`mhtml-edge.zip`、`mhtml-firefox.zip`、`mhtml-safari.zip`。這些 ZIP 未簽署。更新後，重新載入擴充功能並重新整理網頁。
- 在安裝 Xcode 的 Mac 執行 `make extension-safari`，可用 [Apple 的封裝工具](https://developer.apple.com/documentation/safariservices/packaging-a-web-extension-for-safari) 產生 `target/safari/mhtml/mhtml.xcodeproj`，其中包含 macOS 和 iOS 主程式。專案直接參照建置目錄，重跑指令會保留既有專案。新增檔案後需在 Xcode 確認資源清單。要正式散布，需另設發行者、Bundle ID 和簽署。

* * *

## 準備 Chrome 線上應用程式商店資料

在專案根目錄執行 `make extension-cws`。這會建置並測試擴充功能，使用 `zip` 和 `unzip` 封裝及驗證檔案，並用 mhtml 將[商店文案與審查資料](../CHROMEWEBSTORE.md)轉為可離線複製的填表頁。整個流程不會登入商店、上傳或送審。

1. 開啟 `target/chrome-web-store/<版本>/index.html`。各欄純文字放在 `fields/`，圖片放在 `graphics/`，首頁與政策預覽放在 `public/extension/`。
2. **只有 `mhtml-chrome-<版本>.zip` 供商店上傳。** `package-contents.txt` 列出其中的檔案。上層的 `mhtml-<版本>-cws-kit.zip` 包含整份上架資料，供交接使用。
3. [網站建置](../site/build.mjs)會將[擴充功能首頁](../site/src/extension.html)和[隱私權政策](PRIVACY.md)套用[主站版型](../site/src/layout.html)。離線預覽也使用這套版型，請保留整個 `public/` 目錄。網站發布後，請用未登入的瀏覽器確認商店所填網址都可閱讀。

需要更新宣傳圖或截圖時，先依上方說明安裝 Playwright Chromium，再執行 `make extension-cws-images`。這會使用全新設定檔開啟公開的 README，並以自製筆記示範排版。請檢視新圖片，再執行 `make extension-cws` 重新封裝。
