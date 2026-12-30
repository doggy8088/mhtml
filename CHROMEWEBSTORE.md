# mhtml 的 Chrome 線上應用程式商店上架資料

**0.8.0 是本機草稿，尚未送審。** 上傳時只選 `mhtml-chrome-0.8.0.zip`。完整資料包另含圖片、政策與填表說明，請勿整包上傳。

**送審前先公開擴充功能首頁與隱私權政策。** 兩個預定網址在 2026 年 12 月 30 日檢查時均回傳 HTTP 404。請先核對[首頁內容](site/content/extension.zh-TW.md)與[隱私權政策](extension/PRIVACY.md)，公開後用未登入視窗確認兩頁都可直接閱讀。

* * *

## 商店資訊

在 [Chrome 開發人員資訊主頁](https://chrome.google.com/webstore/devconsole/) 的 Store listing 核對以下欄位。名稱和簡介來自 `extension/manifest.json`，如需修改，請在[封裝前](https://developer.chrome.com/docs/webstore/prepare)完成。

| 欄位 | 填寫內容 |
| --- | --- |
| 名稱 | mhtml — Markdown 閱讀器 |
| 簡介 | 在 GitHub 和 Gist 開啟 Markdown 美化版，自選主題、目錄與圖表，還能自動排版 .md 原始文件及下載 HTML。 |
| 主要語言 | 繁體中文，台灣 |
| [建議分類](https://developer.chrome.com/docs/webstore/best-practices#choose_your_extensions_category_well) | Developer Tools 開發人員工具 |
| 成人內容 | 否 |
| 宣傳影片 | 留空 |
| 官方網站 Official URL | 只選後台已驗證且屬於本專案的網域。沒有相符項目時留空。 |

### 詳細說明

```text
在 GitHub 或 Gist 讀 Markdown 時，按 Raw 左邊的「美化版」，就能在新分頁閱讀排版好的文件。想看原始標記，按「顯示原文」即可切換。

讀長篇 README 時，開啟目錄就能跳到指定章節。閱讀器支援程式碼上色、數學公式和 Mermaid 圖表。遇到比較表，還能排序、篩選或匯出 CSV。GitHub 的 Issue、Pull Request 和留言有提供 Markdown 原文時，也能用「美化版」閱讀。

邊讀邊換主題
按上方的主題名稱，選擇跟隨系統、淺色、深色、航空信、花磚或夜市。用左右箭頭就能逐一比較，閱讀位置和表格排序都會保留。還可以在偏好設定調整字型、字級和欄寬。

開啟自己的筆記
按瀏覽器工具列的 mhtml 圖示，選「開啟 Markdown」，貼上文字或拖入檔案。常看線上原始檔時，可勾選「自動將原生 Markdown 轉成 mhtml 版本」。這項功能預設關閉，開啟後會自動排版網址路徑以 .md 結尾、由網站以純文字或 Markdown 顯示的文件。網站直接下載的檔案可以手動開啟。

複製或保存
在美化版按「複製」，貼到支援 HTML 的編輯器可保留排版，貼到純文字編輯器會得到完整 Markdown。先按「顯示原文」再複製，就只會複製純文字。按「下載 HTML」可將整份文件存成一個檔案。

文件在瀏覽器內轉換。mhtml 會檢查符合條件的網址和頁面，找出可閱讀的內容，並暫存開啟文件的原文和來源網址以支援重新整理和相對連結。開發者不會收到你的文件。讀取 GitHub 原始檔或載入外部圖片時，瀏覽器仍會向相關網站發出請求，離線時可能看不到外部圖片。

問題回報 https://github.com/doggy8088/mhtml/issues
```

### 擴充功能首頁

```text
https://mhtml.gh.miniasp.com/extension/
```

### 支援網址

```text
https://github.com/doggy8088/mhtml/issues
```

### 隱私權政策網址

```text
https://mhtml.gh.miniasp.com/extension/privacy/
```

* * *

## 商店圖片

依[商店欄位](https://developer.chrome.com/docs/webstore/cws-dashboard-listing)及[圖片規格](https://developer.chrome.com/docs/webstore/images)準備。以下五張截圖按建議順序排列，都是 1280 × 800 的 PNG。

| 項目 | 檔案 | 畫面 |
| --- | --- | --- |
| 圖示 | [icon-128.png](extension/cws/images/icon-128.png) | 128 × 128，四周各留 16 像素透明邊界 |
| 截圖 1 | [01-options.png](docs/extension-options.png) | 六個主題和即時預覽 |
| 截圖 2 | [02-github.png](extension/cws/images/github.png) | 在公開 README 的 Raw 左側按「美化版」 |
| 截圖 3 | [03-night-market.png](extension/cws/images/night-market.png) | 夜市主題、互動表格與匯出 CSV |
| 截圖 4 | [04-reader.png](docs/extension-reader.png) | 深色主題的單車紀錄、公式、程式碼與複製按鈕 |
| 截圖 5 | [05-raw.png](extension/cws/images/raw.png) | 自動排版的花磚主題、流程圖和公式 |
| 小型宣傳圖 | [promo-440.png](extension/cws/images/promo-440.png) | 440 × 280 |
| 大型宣傳圖 | [promo-1400.png](extension/cws/images/promo-1400.png) | 1400 × 560 |

* * *

## 單一用途與權限

[隱私權表單](https://developer.chrome.com/docs/webstore/cws-dashboard-privacy)的說明以英文提供給審查人員。以下各段可分別複製。

### 單一用途

```text
mhtml turns Markdown from GitHub, Gist, raw .md pages, or text and files the user provides into a readable document in the browser, which the user can copy or save as HTML.
```

### storage 權限理由

```text
Local storage remembers reading preferences such as theme, font size and the opt-in switch for automatic formatting. Session storage keeps the Markdown, file name, optional title and source URL for each open reader tab so it can reload and resolve relative links. The entry is removed when the tab closes. No documents or settings are synced to a server.
```

### 網站存取理由

```text
On github.com and gist.github.com, mhtml checks file links, repository metadata and available discussion Markdown to place a reader button next to supported content. Clicking it opens the selected text or requests its raw file from GitHub. Any HTTP or HTTPS site can serve Markdown. The .md match patterns cover all letter cases. On those pages the script checks the URL and document type. It reads the displayed text for automatic formatting only when the user enables the feature, the path ends in .md and the type is text/plain or text/markdown. It does not refetch the raw page or record a browsing log.
```

### 遠端程式碼說明

```text
No. All executable JavaScript and WebAssembly, including the Markdown and diagram renderers, ship in the extension package. GitHub responses are read as Markdown data. The browser may load images linked in a document. No remote scripts or WebAssembly are downloaded for execution.
```

遠端程式碼選 **No**。套件的 `wasm-unsafe-eval` 供本機 WebAssembly 使用。網站存取由 `content_scripts.matches` 宣告，沒有另列 `host_permissions`。即使自動排版關閉，Chrome 仍可能顯示跨網站存取提示。核對時請參閱 [Google 對遠端程式碼的定義](https://developer.chrome.com/docs/extensions/develop/migrate/remote-hosted-code)。

* * *

## 資料使用與聲明

**建議填報有處理使用者資料。** [Google 使用者資料問答第 3、4 題](https://developer.chrome.com/docs/webstore/program-policies/user-data-faq)涵蓋在裝置上處理的資料。下表依目前功能保守分類，最終勾選項由發行者確認。請搭配[隱私權政策](extension/PRIVACY.md)核對。

| 後台類別 | 建議 | 用途和傳送範圍 |
| --- | --- | --- |
| Website content 網站內容 | 勾選 | 讀取文件、檔名、標題及相關頁面資料，在本機排版。開啟檔案時可能向 GitHub 取得原文。 |
| Web history 瀏覽紀錄 | 勾選 | 判斷當頁網址及暫存閱讀器的來源路徑，用於重新載入和解析相對連結。沒有讀取 Chrome 的瀏覽紀錄清單。 |
| Personal communications 私人通訊 | 勾選 | 支援的 Issue、Pull Request 與留言可能包含非公開討論。原文在本機處理。 |
| Personally identifiable information 個人識別資訊 | 勾選 | 讀取擁有者帳號名稱來定位儲存庫或 Gist。向 GitHub 要求原始檔時，網址可能包含該名稱。 |
| Health information 健康資訊 | 不勾選 | 沒有辨識或彙整健康資料的功能。 |
| Financial and payment information 財務和付款資訊 | 不勾選 | 沒有付款功能，不擷取財務欄位。 |
| Authentication information 驗證資訊 | 不勾選 | 不要求密碼或讀取 Cookie。站內請求可能沿用瀏覽器的登入狀態。 |
| Location 位置 | 不勾選 | 不取得裝置位置或推算所在地。網站在連線時可能收到 IP 位址。 |
| User activity 使用者活動 | 不勾選 | 不追蹤點擊、按鍵、捲動或其他操作紀錄。 |

文件內容由使用者及來源網站決定，可能含有上述任一類別的文字。開發者沒有接收文件、偏好或分析資料的服務。外部圖片與連結的目標網站可能收到請求網址與 IP 位址。複製及匯出由使用者操作，剪貼簿或檔案可能保留原文及非公開路徑。

請發行者逐項核對[有限使用規定](https://developer.chrome.com/docs/webstore/program-policies/limited-use)後親自認證。下列三項尚未在後台簽認。

- [ ] 除規定允許的情形外，不向第三方出售或移轉使用者資料。
- [ ] 不為單一用途以外的目的使用或移轉使用者資料。
- [ ] 不使用或移轉使用者資料來判斷信用或作出貸款決策。

* * *

## 審查測試

不需測試帳密、訂閱或私人檔案，帳密欄留空。可將下面的英文步驟提供給[審查人員](https://developer.chrome.com/docs/webstore/cws-dashboard-test-instructions)。

### 測試步驟

```text
No account, payment or API key is needed. The interface is in Traditional Chinese.

1. Open https://github.com/doggy8088/mhtml/blob/main/README.md and click 美化版 to the left of Raw. The README opens in a reader tab.
2. Use the theme arrows. Click 複製 and paste into a rich text editor for formatted HTML or a plain text editor for Markdown. Click 顯示原文 and then 複製 for plain Markdown only. Return with 美化版. Click 下載 HTML to save the document.
3. Click the extension icon. Enable 自動將原生 Markdown 轉成 mhtml 版本 (off by default). Open https://raw.githubusercontent.com/doggy8088/mhtml/main/README.md in a new tab. The page now shows the reader toolbar. Disable the option to restore the original text.
4. To test offline, click 開啟 Markdown on the options page, paste "# Test" without the quotes, and click 用閱讀器開啟. The new reader shows a heading.
```

* * *

## 發布與帳號

| 項目 | 建議與待確認事項 |
| --- | --- |
| 發行者 | 專案作者為 Will 保哥，見 `Cargo.toml`。請確認後台的發行者名稱與帳號。 |
| 聯絡信箱 | 使用發行者已驗證、可公開收信的信箱。專案未指定商店信箱。 |
| [發布範圍](https://developer.chrome.com/docs/webstore/cws-dashboard-distribution) | 建議選 Public，所有支援地區，免費，無應用程式內購買。 |
| 發布時間 | 建議取消審查通過後自動發布，待發行者確認再手動發布。 |

### 版本說明

```text
從 GitHub 和 Gist 開啟 Markdown 美化版，或自動排版線上的 .md 原始檔。在預覽頁快速切換六個閱讀主題，依顯示模式複製圖文或 Markdown 原文，也能下載單一 HTML 檔案。
```

### 送審清單

1. 在專案根目錄執行 `make extension-cws`。開啟 `target/chrome-web-store/0.8.0/index.html`，核對上傳檔案、圖片與文案。執行 `make extension-browser-test site-test` 驗證閱讀器和網站。
2. 公開網站後，確認 [首頁](https://mhtml.gh.miniasp.com/extension/) 與 [政策](https://mhtml.gh.miniasp.com/extension/privacy/) 都能直接開啟，且從首頁按一次即可讀到政策。不要把本機檔案路徑貼入後台。
3. 在[帳號頁](https://developer.chrome.com/docs/webstore/set-up-account)確認發行者與聯絡信箱。初次使用時先完成[開發人員註冊](https://developer.chrome.com/docs/webstore/register)。
4. 依[上傳說明](https://developer.chrome.com/docs/webstore/publish)操作。首次上架選 Add new item。若已有項目，先確認 0.8.0 高於該項目曾上傳的版本，再從原項目上傳新套件，避免建立重複項目。
5. 填入 Store listing、Privacy、Distribution 和適用的 Test instructions 欄位並儲存。預覽商店頁，核對宣告、網址與圖片順序。發行者確認後才按 Submit for Review，檢查自動發布選項再送出。

### 已知限制

- 原始檔必須在分頁中開啟才能自動排版。若網站強制下載，請在偏好設定中手動開啟該檔案。
- 圖片仍依賴文件中的網址或相對路徑。部分 LaTeX 語法可能無法顯示，例如 `\text{ km/h}`，可將單位寫在公式旁的正文。

### 版本紀錄

| 版本 | 日期 | 變更 | 狀態 |
| --- | --- | --- | --- |
| 0.8.0 | 2026-12-30 | GitHub 與 Gist、原始檔自動排版、主題切換、雙格式複製、HTML 匯出 | 本機草稿，未送審 |

本次未查閱發行者後台，無法確認既有的商店項目、版本或審查紀錄。若收到審查意見，請在此補上日期、原因、修正內容與再次送審的版本。
