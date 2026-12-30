# mhtml 的 Chrome 線上應用程式商店資料

本頁是 2026 年 12 月 30 日的上架草稿，尚未提交。安裝與建置方式見[擴充功能說明](extension/README.md)。

## 商店資訊

| 欄位 | 內容 |
| --- | --- |
| 名稱 | mhtml — Markdown 閱讀器 |
| 簡介 | 在 GitHub 和 Gist 開啟 Markdown 美化版，自選主題、目錄與圖表，還能自動排版 .md 原始文件及下載 HTML。 |
| 建議分類 | 開發人員工具 |
| 主要語言 | 繁體中文 |
| 單一用途 | 把瀏覽器中的 Markdown 轉為方便閱讀與保存的 HTML。 |

### 詳細說明

在 GitHub 或 Gist 閱讀 Markdown 時，按一下 Raw 左邊的「美化版」，就能在新分頁閱讀文件，隨時切回原文。

按預覽上方的主題名稱，直接選擇六個內建主題之一，或用兩側的箭頭逐一比較。切換主題時會保留閱讀位置與表格排序。偏好設定會自動儲存，其他已開啟的閱讀器也會一起更新。

按工具列上的 mhtml 圖示，可開啟目錄、程式碼語法上色、數學公式或 Mermaid 圖表。偏好設定也支援即時預覽和放大預覽。

常讀 Markdown 原始檔時，可勾選「自動將原生 Markdown 轉成 mhtml 版本」。下次開啟網站提供的 .md 純文字或 Markdown 文件時，就會直接顯示排版結果。

要閱讀自己的筆記，按「開啟 Markdown」後貼上原文或拖入本機檔案，也可以為文件指定標題。

按閱讀器或自動排版分頁上方的「複製」，就能把美化版貼到支援 HTML 的編輯器，貼到純文字編輯器則保留 Markdown 標記。只想複製純文字時，先按「顯示原文」再複製。

需要保留文件時，按「下載 HTML」即可離線閱讀。文件內引用的外部圖片仍需要網路連線。轉換在瀏覽器內完成，開發者不會收到你的文件。

問題回報請使用 [GitHub Issues](https://github.com/doggy8088/mhtml/issues)。

* * *

## 圖片與套件

| 資源 | 位置 |
| --- | --- |
| 128 × 128 圖示 | [icon-128.png](extension/icons/icon-128.png) |
| 1280 × 800 偏好設定與即時預覽 | [extension-options.png](docs/extension-options.png) |
| 1280 × 800 閱讀器、主題選單與表格操作 | [extension-reader.png](docs/extension-reader.png) |
| 商店套件 | 在專案根目錄執行 `make extension-pack`，使用 `extension/dist/mhtml-chrome.zip`。 |

## 權限與資料使用

[擴充功能宣告](extension/manifest.json) 只申請 `storage` API 權限，沒有額外的 `host_permissions` 或遠端程式碼。

| 存取範圍 | 使用原因 |
| --- | --- |
| `storage` | 保留本機偏好設定，暫存閱讀器分頁所需的 Markdown，讓使用者重新整理後仍能閱讀。 |
| GitHub 和 Gist 網頁 | 找出 Markdown 來源並加入「美化版」。按下後才向 GitHub 取得需要的原始檔。 |
| 網址中有 `.md` 的 HTTP 與 HTTPS 網頁 | 啟用自動排版後，讀取檔名與 MIME 類型皆符合條件的分頁原文。 |

文件內容在本機處理，沒有分析追蹤。開發者不蒐集、販售或轉交使用者資料，不用於信貸判斷。擴充功能只在按下複製按鈕時寫入剪貼簿，不讀取剪貼簿。網站請求、外部圖片、複製及匯出檔案的說明見[隱私說明草稿](extension/PRIVACY.md)。

## 發布前待辦

1. 由發行者核對帳號、公開聯絡信箱、可見性與發布地區。專案首頁為 [mhtml](https://mhtml.gh.miniasp.com/)。
2. 將隱私說明發布至可公開存取的網址，確認內容與商店資料使用表一致。
3. 依[測試步驟](extension/README.md) 核對套件。審查可使用公開的 [README](https://github.com/doggy8088/mhtml/blob/main/README.md) 與其 Raw 連結，無需登入。網站直接下載的檔案不會在分頁內自動排版。

## 版本與審查

| 版本 | 日期 | 內容 | 狀態 |
| --- | --- | --- | --- |
| 0.8.0 | 2026-12-30 | GitHub、Gist、自動排版、預覽時快速切換主題、複製與 HTML 匯出 | 本機草稿，尚未送審。 |
