# fabDev 穩定基線與 Roadmap

> 更新日期：2026-12-30
> 目前階段：[fabDev 0.1.35](https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.35) 已提供 Windows 11 x64 與 macOS 13+ ARM64，Agent Protocol 為 `45`。選裝 Runtime 由 [fabdev-runtimes 的 catalog-v7](https://github.com/JimmyWon1028/fabdev-runtimes/releases/tag/catalog-v7) 獨立管理。

## 2026-12-30 fabDev 0.1.35

- Windows 11 x64 與 macOS 13+ ARM64 於 19:43:53（Asia/Taipei）同步發布。Release ID `503837464`，Annotated Tag `v0.1.35` 指向 [1053562](https://github.com/JimmyWon1028/fabdev/commit/10535624460a900b4239d9f73acee5eafd0e62f8)。依 [AGENTS.md](../AGENTS.md)，收到發布指示後，兩平台安裝包在同一份草稿完成驗證即一起發布為 Latest。
- PHP 下載完成並確認安裝後，版本卡片顯示安裝與健康檢查進度。成功後在同一張卡片顯示安裝完成，取消或失敗不會顯示成功。Repository Owner 已回報功能測試通過。
- Desktop 186、Release 26、Rust 351、Helper 10 項測試通過，另略過 7 項 Rust 測試。前端建置、lint、差異檢查及 [Windows CI](https://github.com/JimmyWon1028/fabdev/actions/runs/52739791581) 通過。安裝與更新程序未變，沿用先前人工驗收，未重跑安裝或移除。Runtime Catalog v7 的 23 個套件通過本版清單驗證，未修改選裝 Runtime。
- [Windows Setup](https://github.com/JimmyWon1028/fabdev/releases/download/v0.1.35/fabDev-Community-0.1.35-windows-x64-setup.exe) 為 50,096,139 bytes，SHA-256 `2e9f6354069833b638186b2d0da61266a73c74a0365cedd1d2eec62caa0862b1`。使用 CI Artifact `18237535329`，通過 NSIS 內容、版本與 x64 執行檔檢查。
- [macOS DMG](https://github.com/JimmyWon1028/fabdev/releases/download/v0.1.35/fabDev-Community-0.1.35-macos-arm64.dmg) 為 116,658,151 bytes，SHA-256 `d5eef9bba2ba02074dbb0f4c6d718c0344de083cbca5f605ff160ab9e889efd5`。通過映像、28 份內部校驗、ad-hoc 簽章、ARM64 與版本檢查。四個內建 Runtime 與 0.1.34 DMG 逐位元相同。
- 草稿與公開下載的七個附件共 166,757,568 bytes，逐一核對 GitHub digest、大小、檔案內容、個別與總 SHA-256。Latest 的兩份 Manifest 逐位元相同，僅列 Windows x64 與 macOS ARM64。
- 使用本版 `fabdev-updater` 查詢公開更新清單，分別指定 Windows x64 與 macOS ARM64。兩者以 `0.1.34` 查詢均取得對應的 `0.1.35` 安裝包，以 `0.1.35` 查詢均回報已是最新版。發布後沒有殘留草稿。

## 2026-12-29 fabDev 0.1.34 補齊 macOS ARM64

- 依指定格式將 GitHub Release 與說明主標題統一為 `fabDev 0.1.34`。後續版本沿用 `fabDev <版本號>`，平台資訊放在內文。公開頁面、標籤、發布時間與七個附件已核對。

- 從 `v0.1.34` 的相同提交 `8b5a4b0700faed7eea49612bafe769f1f6289a3d` 建立乾淨的隔離工作目錄。Desktop 182、Release 26、Rust 351、Helper 10 項測試通過，另略過 7 項 Rust 測試。lint 和 Git 差異檢查通過。使用 `pnpm run build:community:macos` 重新打包。
- [macOS 13+ ARM64 DMG](https://github.com/JimmyWon1028/fabdev/releases/download/v0.1.34/fabDev-Community-0.1.34-macos-arm64.dmg) 為 116,658,137 bytes，SHA-256 `ab5697c4a01456742b86633b508500108198a0b10ae586ac96c82ed8c8660053`。通過磁碟映像驗證、外部與 28 份內部校驗、App／CLI／Agent 版本、含 Helper 在內的四個 ARM64 執行檔架構、最低系統版本、動態相依與 ad-hoc 簽章檢查。未執行使用者端安裝、啟動或移除。
- 已核對 0.1.33 的公開 DMG、封裝腳本、內建清單、描述檔及 SHA-256。重用 dnsmasq 2.93、Nginx 1.30.4、PHP 7.4.33 與 8.2.35，四個封裝均與上一版逐位元相同。未變更選裝 Runtime 或 Catalog。
- 原 Release `502423060` 新增 DMG 及其個別校驗檔，替換 `SHA256SUMS`、App 與 Stable Manifest，更新中英文發布說明。保留原標籤、提交、發布時間和 Manifest 的 `publishedAt`。Windows 安裝包與個別校驗檔的 Asset ID、大小、digest 和內容未變。
- 七個公開附件共 166,749,412 bytes，已匿名下載核對 GitHub digest、大小、逐位元內容、個別與總 SHA-256。Latest 的兩份更新清單逐位元一致，只列 Windows x64 與 macOS ARM64。

## 2026-12-29 fabDev 0.1.34

- Repository Owner 確認 Windows 實機驗收通過並核准正式發布。沿用 [Windows x64 CI 52526254778](https://github.com/JimmyWon1028/fabdev/actions/runs/52526254778) 的 Artifact `18147158338`，未重建安裝包。Annotated Tag `v0.1.34` 的 Tag Object 為 `c964840d28b0d2ee29eaf1f7cb0924d9b0d7d9f4`，指向 [main 提交 8b5a4b0](https://github.com/JimmyWon1028/fabdev/commit/8b5a4b0700faed7eea49612bafe769f1f6289a3d)。
- Sites 支援指定完整 PHP 版本，PHP 頁面依實際使用版本統計和保護，清單保留可重新安裝的舊版本。候選版提交前通過 569 項自動測試、lint 和前端建置。Windows CI 通過 FastCGI、Rust、NSIS 檢查，正式發布前另通過 26 項發布規則測試。
- [Windows 安裝包](https://github.com/JimmyWon1028/fabdev/releases/download/v0.1.34/fabDev-Community-0.1.34-windows-x64-setup.exe) 為 50,087,997 bytes，Asset ID `965231710`，SHA-256 `679c2d905ad56745e026cda240ecd173f6a53baadb0cc42c074adf30bfe073f5`。Setup 與 Desktop 版本均為 0.1.34.0，Desktop、Agent、Helper、PHP CLI 與 CGI 均為 x64。內建 Runtime 與 0.1.33 比對，199 個檔案逐位元相同，manifest.json 僅欄位排序不同。PHP 7.4.33 與 8.2.35 的檔案也已核對官方 ZIP。
- Release ID `502423060` 於 2026-12-29 21:24:58（Asia/Taipei）發布為 Latest Stable。Manifest 的 `publishedAt` 固定為 `2026-12-29T13:21:46Z`。5 個附件共 50,090,157 bytes，草稿及正式發布後均回下載比對 GitHub digest、大小、內容、個別與總 SHA-256。匿名 Latest 頁面與兩份 Manifest 驗證通過，僅列 Windows x64，未殘留草稿。
- 首次發布時先提供 Windows 11 x64，現已補齊 macOS ARM64。未重打或更動線上 Runtime。0.1.33 的公開附件維持原狀。

## 2026-12-29 PHP 移除後重新安裝與 Runtime Catalog v7

- 先前清單 v6 沒有列出舊套件，Desktop 也只保留每個系列的最新線上版本。本機 dev 現在依完整版本合併已安裝與線上項目。移除後保留仍有套件的版本，清除該版本的更新和完成狀態。Agent 安裝較舊版本時，使用對應版本的服務設定執行健康檢查，避免誤測同系列新版。全域及站台使用中的版本仍受移除保護。
- [catalog-v7](https://github.com/JimmyWon1028/fabdev-runtimes/releases/tag/catalog-v7) 於 20:48:44（Asia/Taipei）發布為 Latest，Release ID `502380462`。標籤與 Runtime 倉庫 `main` 同指向[完整索引提交 0f45fed](https://github.com/JimmyWon1028/fabdev-runtimes/commit/0f45fedc4c5bc07cfaee29d79ae4404651af2798)。`runtime-index-v1.json` 保留 v6 全部 14 項，恢復 macOS ARM64 和 Windows x64 的 8.2.35、8.4.24、8.4.27、8.5.10，另恢復 Windows x64 的 8.2.33，合計 23 項。macOS 8.2.33 僅曾隨 App 內建，依指定範圍未加入。
- 已下載上述 9 個原封裝，比對原清單來源紀錄、大小、GitHub digest 和 SHA-256。新附件僅有 `fabdev-runtime-v2.json` 與 `SHA256SUMS`。清單 SHA-256 為 `14bbbfd85ed62a187981c826b41f79c2a29f8c658d30bb169063b5944c21c59d`。草稿及發布後的固定網址與 Latest 公開下載均逐位元相符，通過 0.1.32 和 0.1.33 清單驗證。前六版附件 ID、大小和 digest 均未變更。
- macOS 隔離 dev Agent 使用上述四個實際封裝通過安裝、移除、重裝，核對 CLI、安裝紀錄、移除標記和清單狀態。發布後再以全新隔離目錄從公開 Latest 讀取 8 個 PHP 版本，從 GitHub 下載 8.4.27，安裝、移除並從已驗證快取重裝成功。全域維持 8.2.37，8.4.29 保留。WebKit 使用 v7 清單及模擬安裝狀態，確認移除 8.4.27 後同一列可按「安裝」，重裝後沒有重複列。
- `pnpm test` 通過 Desktop 182、Release 24、Rust 350、Helper 10，共 566 項，另略過 7 項 Rust 測試。`pnpm lint`、前端建置、dev Agent 建置與簽章驗證、Windows GNU 交叉編譯檢查和 `git diff --check` 通過。未做 Windows 實機重裝。未更動使用者的 PHP 或站台，未推送 App 原始碼、重打 App 或改動正式版。0.1.33 正式版仍按系列顯示線上版本。

## 2026-12-29 macOS dev 的 Sites 可指定已安裝的完整 PHP 版本

- 原本顯示完整版本後仍按系列合併選項。現在站台清單和新增站台可選所有已安裝版本，切換直接送出完整版本。原有系列設定按網域對應實際執行版本，搜尋與排序也採用該版本。「-」保留靜態站台限制。新增表單預設選全域完整版本。
- 本機 Agent Protocol 更新至 45，App 仍為 0.1.33。SQLite 保留原系列欄位，新增可空的 `php_runtime` 儲存固定版本。已發布的 Protocol 44 僅依系列選版。站台指定不存在的版本時切換失敗並回復。使用者的 PHP 設定仍按系列共用，各版本分開產生服務設定及 FastCGI 端點。
- 實際 dev Agent 在隔離資料目錄通過重新啟動、指定版本保留、拒絕移除與切換失敗回復。另用僅將系統入口健康檢查指向臨時埠的測試副本，透過 Nginx 同時取得三個站台 HTTP 200，分別執行 8.2.33、8.2.35、8.2.37。單站切換、切回、重啟、轉為靜態站及移除閒置版本通過。停止後檢查測試埠、PID 檔與 Socket 均已釋放。
- 隔離 WebKit 以模擬資料驗證選單六個版本與靜態選項、選取 8.2.33 送出完整版本、新增預設值及文字寬度。Windows GNU 交叉編譯檢查通過，未做 Windows 實機測試。未操作使用者站台或移除本機 PHP。由使用者啟動 dev 驗收，未推送或重發安裝包。

- 前端建置、開發版 Agent 建置與簽章檢查、`pnpm lint`、`git diff --check` 均通過。`pnpm test` 通過 Desktop 180、Release 24、Rust 349、Helper 10，共 563 項，另 7 項 Rust 測試略過。

## 2026-12-29 macOS dev 的 Sites 顯示完整 PHP 版本

- `apps/desktop/src/views/SitesView.vue` 的站台清單、新增選單及切換成功訊息使用 Agent 回報的實際修補版本。同系列尚未有站台時，依 Agent 排序顯示已安裝的最高修補版本。服務狀態變更或重新整理 Site Home 時更新清單。每系列仍只有一個選項，儲存及切換沿用原系列值，靜態站台保留「-」。
- `apps/desktop/src/utils/site.ts` 可用系列或畫面上的完整版本搜尋。`apps/desktop/src/styles.css` 只調整 PHP 選單的內距，保留原欄寬。回歸測試位於 `apps/desktop/src/views/SitesView.test.ts` 和 `apps/desktop/src/utils/site.test.ts`。
- 已核對本機 Vite 提供新版 Sites，Agent 回報 22 個站台使用 8.2.37、3 個使用 7.4.33。隔離 macOS WebKit 使用模擬站台驗證服務狀態變更時從 8.2.35 更新為 8.2.37、切換 7.4.33 送出 7.4、新增站台全域版本標示及選單文字寬度。未更動實際站台或重啟服務，實際 Desktop 畫面留給使用者驗收。未推送、進版或重新打包。

- 前端建置、`pnpm lint` 與 `git diff --check` 通過。`pnpm test` 通過 562 項，另 7 項 Rust 測試略過。

## 2026-12-29 macOS dev 依完整 PHP 版本統計站台並保護使用中的版本

- 核對 v0.1.31、v0.1.32、v0.1.33 標籤，兩平台共用的清單與移除檢查都只比對主版及次版，導致同一批 22 個站台重複列在每個 8.2 修補版本。新回歸測試在修正前重現誤判。
- `crates/services/src/lib.rs` 記錄每個 PHP-FPM／CGI 子程序實際啟動的 Runtime 目錄。程序仍在執行時保護該目錄，沒有執行中的程序時沿用啟動邏輯，依數字選擇該系列具備服務執行檔的最高修補版本。另測試移除舊版後 Managed／System MariaDB Socket 切換。
- `crates/agent/src/main.rs` 讓清單與移除共用完整路徑的站台統計，保留全域版本的移除保護。未修改站台資料、UI、Agent Protocol 或 CLI 整合。獨立啟動的 PHP CLI 程序不列入站台數量。
- macOS ARM64 dev Agent 使用 22 個隔離站台與 Runtime 副本實測，8.2.37 顯示 22，8.2.35 和 8.2.33 顯示 0，兩個舊版可移除。第一次啟動服務時系統入口未就緒，另以測試副本將入口健康檢查指向隔離埠。8.2.35 運行時新增 8.2.37 並切為全域，兩者均受保護。移除 8.2.33 後 HTTP 200 仍回報 8.2.35。重啟後 HTTP 200 回報 8.2.37 並可移除 8.2.35。停止後測試埠、PID 檔與 Socket 均已釋放。
- `pnpm test` 通過 559 項，另 7 項 Rust 測試略過。`pnpm lint`、`git diff --check`、dev Agent 建置及本機簽章驗證通過。僅更新本機 dev，未移除使用者的 Runtime。Desktop 實際按鈕由使用者重啟 dev 後驗收。未測 Windows 實機、推送、進版或重發安裝包。

## 2026-12-29 本機 dev 更新 PHP 8.2.37、8.4.29 並修正 macOS 線上安裝

- Runtime 發布後另獲授權更新本機 dev。Agent 0.1.33 讀取 Catalog v6 並驗證 8.4.29 成功，安裝時卻拒絕該版本。原本 macOS 線上安裝只接受 8.4.24 與 8.5.10，已發布的 App v0.1.33 也有這個限制。這次只改本機 dev，尚未推送、進版或重新發布 App。
- `crates/agent/src/main.rs` 讓線上與本機 PHP 安裝共用既有系列規則。macOS 支援 7.4、8.2、8.3、8.4、8.5，Windows 維持既有版本解析。平台、架構、Catalog、大小、雜湊與安裝時健康檢查均保留。新增回歸涵蓋修補版本、不支援系列、錯誤格式及未知平台。
- 透過修正後的 dev Agent 讀取線上清單，重用 v6 公開下載且已核對的兩個 ARM64 封裝，由更新流程重驗並安裝。8.2.35 升為 8.2.37，8.4.24 升為 8.4.29，兩份安裝紀錄的序號及雜湊均正確。保留舊版，FabDev 全域 PHP 仍為 8.2 系列，未啟用終端機整合。站台定義未變，原有 ini 只更新受管路徑。安裝前 dev 已退出，完成後關閉暫時 Agent。
- 兩版以實際服務 ini 通過 CLI、cURL、OpenSSL、GD、MySQLi、PDO MySQL、OPcache、隔離 PHP-FPM FastCGI 與 Nginx HTTP 檢查。未啟動使用者站台，也未測試桌面 UI 操作。完整測試通過 558 項，另 7 項 Rust 測試略過。

## 2026-12-29 PHP 8.2.37 與 8.4.29 雙平台 Runtime 發布

- [catalog-v6](https://github.com/JimmyWon1028/fabdev-runtimes/releases/tag/catalog-v6) 於 19:48:37（Asia/Taipei）正式發布為 Latest，Release ID `502300157`。標籤與 Runtime 倉庫 `main` 同指向[完整索引提交 9c455fc](https://github.com/JimmyWon1028/fabdev-runtimes/commit/9c455fcc024f0c43bdaf171888843f85f67c7980)。本次僅提交 `runtime-index-v1.json`，以 v5 公開清單為準，將倉庫原有的 12 項補齊為 14 項。
- Windows x64 與 macOS ARM64 的 PHP 8.2.35、8.4.27 分別更新為 8.2.37、8.4.29。其餘 10 項完整保留。最低 App 0.1.32、Agent Protocol 37。固定 Latest 入口驗證為序號 6，Catalog SHA-256 為 `4dc5766e8a2103e7119dfe9b0db7f8fa9f1a64d6c362ffed59997119de46a91e`。
- 依 App v0.1.33 的腳本建置。Windows 官方 NTS ZIP 通過 SHA-256，兩份封裝共 161 個檔案與官方原檔逐位元相同。在 Windows 11 x64 隔離測試 CLI、PHP-CGI FastCGI、cURL、OpenSSL、GD、MySQLi、PDO MySQL、OPcache。首次清理時 OPcache DLL 尚未釋放，確認程序結束並清理後重測，兩版均通過，測試埠與暫存目錄已釋放。
- macOS 官方原始碼通過 SHA-256、PGP 簽章和完整指紋檢查。實際封裝解壓後驗證 CLI、PHP-FPM FastCGI、Nginx HTTP、擴充及 62 個 Mach-O 的 ARM64 架構、最低 macOS 13.0 和動態相依路徑。Runtime 模組 29 項測試通過。
- 草稿及公開版各 10 個附件共 171,703,227 bytes，兩階段均回下載並通過 GitHub digest、大小、逐位元、個別與總 SHA-256 驗證。公開版驗證使用未登入網址。舊版 v1、v4、v5 附件與 App Release 比對不變，無殘留 Runtime 草稿。
- 未更新 App 安裝包、內建 Runtime、本機已安裝 PHP 或站台設定。實際使用者透過 App 重新整理、下載、安裝與切換站台仍待驗收。保留舊版即可切回。已發布檔案沿用不可覆寫規則。

## 2026-12-29 Windows-first Stable 0.1.33 補齊 macOS ARM64

- 從 Annotated Tag `v0.1.33` 的 Commit `3e58a79d0b766bbe877ab2a6a9c69ba6117ac0a6` 建立乾淨的隔離工作樹，執行 `pnpm run build:community:macos`。四個版本來源一致，Agent Protocol 維持 `44`。Desktop 178、Release 26、Rust 346、macOS Helper 10 項測試通過，另 7 項 Rust 測試 ignored。`pnpm lint` 與 `git diff --check` 通過。
- [macOS 13+ ARM64 Community DMG](https://github.com/JimmyWon1028/fabdev/releases/download/v0.1.33/fabDev-Community-0.1.33-macos-arm64.dmg) 為 116,632,403 bytes，SHA-256 `60975c1c7f4dfbc3ba424a1b1caa68452b34e1356714b7c73e565ea6d866e11f`。磁碟映像驗證、外部校驗、28 份內部校驗、App／CLI／Agent 版本及包含 Helper 在內的四個 ARM64 執行檔、最低版本 13.0 和 ad-hoc 簽章均通過。未經 Apple 公證。
- 比對兩版封裝腳本與清單後，核對 0.1.32 已驗證 DMG 及各自描述檔的 SHA-256。重用的 dnsmasq 2.93、Nginx 1.30.4、PHP 7.4.33、PHP 8.2.35 與前版內建封裝逐位元相同。
- 同一 Release `502227532` 新增 DMG 與個別校驗檔，替換 `SHA256SUMS`、`fabdev-app-v1.json`、`fabdev-stable-v1.json`，並更新 Release Notes。Tag、發布時間、Manifest 的 `publishedAt` 及 Windows 安裝包與個別校驗檔的 ID、大小、digest、內容均不變。
- 全部 7 個公開附件共 166,705,496 bytes，已匿名回下載核對 GitHub digest、大小、逐位元內容、個別與總 SHA-256。Latest 兩份更新清單逐位元一致，只含 Windows x64 與 macOS ARM64。選裝 Runtime `catalog-v5` 和 18 個附件未變。未執行本機安裝、啟動、更新或移除，未修改 MT。

## 2026-12-29 Windows-first Stable 0.1.33

- Repository Owner 確認 Windows 測試通過並核准正式發布。沿用 [Windows x64 CI Run 52498529144](https://github.com/JimmyWon1028/fabdev/actions/runs/52498529144) 的同一份安裝包，未重新建置。候選提交前 560 項測試與 lint 通過，另 7 項 Rust 外部環境測試 ignored。Windows CI 的 Rust 測試 310 項通過，3 項 ignored，含本次 3 項新回歸。
- [v0.1.33](https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.33) 於 2026-12-29 18:40:13（Asia/Taipei）發布為 Latest Stable。Release ID `502227532`，Annotated Tag Object `da3b4c2189cb69661082b59f1dab7710af2149b2`，Commit `3e58a79d0b766bbe877ab2a6a9c69ba6117ac0a6`。Manifest 固定 `publishedAt` 為 `2026-12-29T10:35:22Z`。
- Windows 11 x64 安裝包 `fabDev-Community-0.1.33-windows-x64-setup.exe` 為 50,069,815 bytes，SHA-256 `e30a636acc3c746616f42c551554c7fe6462efcb4e11ad23ad3755ad77a90d82`。草稿與正式版 5 個附件共 50,071,975 bytes，均已回下載逐位元比對、核對 GitHub digest、大小、總表與個別 checksum。匿名 Latest 入口及兩份相同的 Manifest 驗證通過。未保留廢棄草稿。
- 修正 Windows 受管 PHP cURL 驗證本機 HTTPS Proxy 的問題。更新時完整退出 fabDev，安裝後啟動 Web 服務，無須重建使用者 CA。Agent Protocol 維持 `44`。未更動安裝程序或 Runtime，已確認 `catalog-v5` 的 Release ID 和 18 個附件的 ID、大小及 digest 不變。
- 首次發布時只提供 Windows x64，當時 macOS ARM64 尚為 0.1.32。後續已補齊同版 macOS，詳見上方紀錄。

## 先前發布紀錄

fabDev Desktop Community `v0.1.32` 已完成 Windows-first Publish 與同版 macOS ARM64 補發布。Release ID `423122317` 的 7 個 App-only Assets 共 167,216,189 bytes，已全部匿名公開下載驗證；Latest Manifest 同時且只列 Windows x64 與 macOS ARM64 Installer。Windows Binary 及個別 checksum 的 Asset ID／大小／digest／位元組、Annotated Tag／Commit、Release 與 Manifest 的固定時間均未改變。專案目前以穩定維護為優先，下方未完成項目不得描述為已完成。

前版 `v0.1.31` 的跨平台 Assets 保持可用。

## 2026-12-29 Windows x64 0.1.33 發布前候選驗證

- 本次沿用 0.1.32 及其後移除 Connect 發行附件的修正，進版至 0.1.33。Protocol 44、安裝與更新程序、bundled Runtime 及線上 Runtime Catalog 均維持原樣。Windows x64 測試安裝包已通過 Repository Owner 驗收。
- Windows 受管 PHP-CGI 使用 `services/php/<minor>/php.ini`。PHP 8.2 的 cURL 優先讀取 `openssl.cafile`，其次讀取 `curl.cainfo`。原設定未包含本機 CA 時，連向 HTTPS Proxy 會回 cURL 60、驗證碼 20。
- Agent 按版本產生 `services/php/<minor>/fabdev-curl-ca.pem`。保留有效的自訂 CA 檔案來源，未指定時依序使用可用的 OpenSSL 憑證檔或 Windows ROOT 的 TLS 伺服器信任來源。排除舊的 fabDev 根，核對本機 CA 指紋後加入目前的公開根。首次簽發和重新簽發時更新既有信任包。原始 INI 和自訂 PEM 保持不變。Windows ROOT 快照不會自行補齊缺少的公開根，使用者改動外部 CA 檔後須重建服務設定。
- 進版前已在隔離的 Windows 11 環境以 PHP 8.2.35、OpenSSL 3.0.22、Nginx 1.30.4 重現並驗證修正。以站台服務 INI 執行 CLI 和實際 CGI，保持主機與鏈驗證，僅做 TLS 握手，未指定 CURLOPT_CAINFO。兩者從 60/20 變為 0/0。原先可用的公開與自訂 CA 保持 0/0，未信任 CA、主機不符、輪替前的憑證均被拒絕。7.4.33 與 8.2.35 切換、重建、重啟及 CA 輪替通過。靜態站台 PHP 仍回 403。
- 提交前 `pnpm test` 通過 Desktop 178、Release 26、Rust workspace 346、Helper 10 項，共 560 項，另有 7 項外部環境測試 ignored。`pnpm lint` 與 `git diff --check` 通過。
- 測試安裝前完整退出原版。安裝後啟動 Web 服務即可重建設定，不需手改 PHP、重新建立 CA 或同步檔案到應用專案。Windows 發布結果見本頁上方。

## 2026-10-25：撤下 0.1.32 遺留的 Connect 下載附件（本機未更新）

- Repository Owner 指出已取消 Connect 且「Release 還提供 Connect.exe」。Windows 0.1.32 的分享入口與 CLI 分享命令已移除、Agent 拒絕 `StartLanShare`；公開 Installer 的 SHA-256 與既有已解包候選一致，安裝內容不含 Connect.exe，Agent Binary 包含停用回應。問題限於獨立 Release 附件，未重建 Windows。
- 只刪除 `fabDev-Connect-0.1.32-windows-x64.exe` 與個別 checksum，替換只列兩個 Installer 的總 `SHA256SUMS` 並更新 Release Notes。Windows Installer、macOS DMG、兩份個別 checksum、兩份 Manifest 的 Asset ID／大小／digest／位元組均保持不變；Tag／Commit、Release ID `423122317`、Release 與 Manifest 固定時間均不變。舊版 Release 與 Runtime catalog-v5 未改動。
- 最終 7 個 App-only Assets 共 167,216,189 bytes，已全部從未登入公開 URL 重新下載，GitHub 大小／digest、逐位元、兩份個別與總 SHA-256、兩份 Manifest 逐位元及 Windows x64／macOS ARM64 平台清單驗證通過。Latest Release 保持 0.1.32；Connect.exe 與其 checksum 的原下載 URL 均為 HTTP 404。
- 隔離的 `codex/retire-connect-distribution` 分支移除 Windows 候選與 Draft 的 Connect 建置／上傳，產生器明確拒絕舊 Connect 輸入，更新 Windows-first 5 個／跨平台 7 個附件驗證。針對性 Release 測試 26 項通過，含拒絕 Connect 且不建立輸出目錄；Repository Owner 後續明確授權「提交並推送發布流程修正，本機不要更新」，本次提交納入流程修正與相關發布文件，推送至隔離分支。未手動觸發 CI 或打包；原 main 工作區與本機 App／Runtime／設定／服務不更新。

## 2026-10-25：macOS 0.1.32 同版補發布（本機未更新）

- Repository Owner 明確授權「重新打包並補發布 macOS 0.1.32，本機不要更新」。從已發布 Annotated Tag `v0.1.32` 的 Commit `d902d92dea123413232e52036ae1c8430b765aad` 建立獨立 detached worktree，建置前後工作樹乾淨；未修改 Tag 程式碼、共用設定、版本或 Tag，也未重建 Windows Binary。
- 前版公開 macOS 0.1.31 DMG 的 GitHub digest、大小、SHA-256 與 `hdiutil verify` 通過；從該 DMG 抽出的 dnsmasq／Nginx Archive 與 descriptor 雜湊相符，但逐檔最低版本檢查發現 dnsmasq 及 Nginx／相依庫宣告 macOS 26，因此拒絕重用。只重建實際受影響的 bundled dnsmasq 2.93／Nginx 1.30.4，沿用 Tag 的官方來源、SHA／PGP 與功能選項，以固定來源相依及 macOS 13 部署目標構建；未改動產品來源。PHP 7.4.33／8.2.35 重用同批已驗證的 macOS 13 Archive，來源雜湊／PGP Fingerprint 與 Tag manifest 一致，未重新編譯 PHP 或重建線上 Runtime Package／Catalog。
- 四個 bundled Runtime 的 descriptor、大小、SHA-256、66 個 ARM64 Mach-O、macOS 13 最低版本與可搬移相依全部通過。獨立高埠 DNS 查詢、Nginx → PHP 7.4.33／8.2.35 HTTP 回應、停止後 Port 清理均通過；未改動既有 Helper、resolver、CA 信任或原本服務。
- 固定 Tag 的完整 `pnpm test` 通過 Desktop 178、Release 24、Rust workspace 346、macOS Helper 10 項，共 558 項，另 7 項 Rust 外部環境測試 ignored；`pnpm lint` 通過，來源工作樹保持乾淨。未執行 App 安裝／啟動／更新／移除，安裝程序人工驗收依規則沿用既有結果。
- 新 DMG 為 117,120,171 bytes，SHA-256 `a53dc1d75fffb1e1fe04cd92a8d041c76a72c623bcad887b9c2528808882fc7d`。`hdiutil verify`、外部 checksum、唯讀掛載後 28 份內部 checksum、App／CLI／Agent 0.1.32、主要 Binary ARM64／macOS 13、App／CLI／Helper 的既有 ad-hoc 簽章及四個 bundled Archive 一致性通過，預設 PHP 8.2.35。驗證完成已卸載測試映像，未執行 App 或安裝程序。
- 補入前重新下載並驗證全部 7 個既有 App Assets。依序只新增 DMG 與個別 checksum，再替換跨平台 `SHA256SUMS`、`fabdev-app-v1.json`、`fabdev-stable-v1.json` 與 Release Notes。Windows Setup／Connect／兩份個別 checksum 的 ID、大小、digest、位元組不變；Release ID `423122317`、Tag Object `ad722873482518a042e38fb400b3922950fbaa22`、Tag Commit、Release `published_at=2026-10-25T03:30:28Z` 與 Manifest `publishedAt=2026-10-25T03:19:16Z` 保持不變。
- 補齊後全部 9 個 App-only Assets 共 167,963,917 bytes 已從未登入公開 URL 重新下載，大小、GitHub digest、逐位元、三份個別與總 SHA-256、兩份 Manifest 與 Latest 固定入口一致性均通過；公開 Release／Latest 頁回應 HTTP 200，Latest Manifest 同時且只列 Windows x64 與 macOS ARM64 Installer。Runtime catalog-v5 的 Release ID／既有 Asset ID／大小／digest 不變，沒有殘留 Draft。原 main 工作區、本機已安裝 App／Runtime、全域 PHP、設定與服務均不更新；README／發布紀錄只保留隔離工作樹文件修改，未提交或推送。

## 2026-10-25：App 0.1.32 Windows-first Stable Publish

- Repository Owner 明確要求「fabDev 0.1.32 也打包上傳，本機不要更新」。沿用隔離的 `codex/php-runtimes-0.1.32` 候選來源；依 Windows-first 順序建置 Windows x64 Installer 與 Connect，先上傳 App-only Draft，當時不 Publish；後續依下列明確授權完成 Publish，仍不更新本機 App／Runtime／設定或重啟既有服務。候選提交／推送使用隔離分支，保留原 main 工作區。
- 候選包含先前已測試的 PHP 8.2.35 bundled 升級、Windows PHP 8.5 內建 OPcache 設定、Sites 單一專案路徑、取消局網分享、既有清單版面修正與 macOS dev SDK 工具鏈修正；App 四個版本來源及 13 個 Cargo 套件維持 `0.1.32`，Protocol `44` 不變。已發布的 Runtime catalog-v5 與其套件不重新建置或上傳到 App Release。
- Windows VM 以 TEMP 中的獨立 Node 執行發布契約測試，重現兩個 macOS Shell fixture 因無 Bash 而回報 `spawn bash ENOENT`。這兩項只在 POSIX Host 執行，Windows 保留其餘發布契約。修正後 Windows 22 項通過、2 項略過，macOS 24 項全數通過；臨時工具及來源已清理，未修改 PATH 或已安裝 Runtime。
- 提交候選前重新執行完整 `pnpm test`：Desktop 178、Release 24、Rust workspace 346、macOS Helper 10 項，共 558 項通過，另 7 項 Rust 外部環境測試 ignored；`pnpm lint` 與 `git diff --check` 通過。
- 安裝／更新程序、Windows Helper、NSIS template／hooks 與 updater 相較 v0.1.31 未變，依 Repository Owner 規則沿用既有安裝程序人工驗收；不重跑安裝／啟動／移除、完整 Runtime／HTTPS 流程或 Windows 實機 smoke test。候選 CI 與靜態驗證不描述為新的實機啟動驗收。

- 已測試候選 Commit `d902d92dea123413232e52036ae1c8430b765aad` 已推送至隔離分支。單次 [Windows x64 CI Run `40156449901`](https://github.com/JimmyWon1028/fabdev/actions/runs/40156449901) 於台北時間 2026-10-25 10:58:08～11:17:14 全部成功，包含前端、發布契約／NSIS 靜態檢查、PHP 8.2.35 FastCGI worker pool、MSVC workspace／Rust 測試、Connect 及 NSIS 建置；沒有重跑候選 CI 或製作 macOS DMG。
- 同次 CI 的 Installer／Connect Artifact ZIP 已經 GitHub digest、大小及完整性驗證。Installer 內外實際版本為 `0.1.32.0`，Desktop／Agent／Helper／Connect 為 x64，bundled PHP `7.4.33`／`8.2.35` 逐檔與固定 SHA-256 的官方 ZIP 相同，預設 PHP `8.2.35`，兩個 receipt 與來源 manifest 一致。未執行安裝或 App 啟動。
- Annotated Tag `v0.1.32` 的 Tag Object `ad722873482518a042e38fb400b3922950fbaa22` 固定指向上述候選 Commit。[0.1.32 Windows-first Release](https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.32) 的 Release ID 為 `423122317`，Draft 階段為 `draft=true`、`prerelease=false`、`published_at=null`，後續 Publish 見下列紀錄。
- Draft 共 7 個 App-only Assets、50,842,628 bytes：Windows x64 Installer、Connect、兩份個別 checksum、總 SHA256SUMS 及兩份 App Manifest。全部重新下載，GitHub digest／大小、逐位元、個別與總 SHA-256、兩份 Manifest 逐位元一致及只列 Windows x64 Installer 的契約均通過；沿用同次 CI Binary，未重新建置。
- Installer SHA-256 `dd6af533bde28b72dce9588ba4aa6570b941436cf6a33607a0294ef3b31c90f7`；Connect SHA-256 `9f572923367b940f0855766a1f0244109a6a0609a8844caf6ae74387438f920e`。Manifest 固定 `publishedAt=2026-10-25T03:19:16Z`（台北時間 2026-10-25 11:19:16）、Protocol `44`。Draft 階段公開 App Latest `v0.1.31` 與 Runtime Latest `catalog-v5` 的 Release ID／既有 Asset ID／大小／digest 保持不變；當時尚未 Publish App 0.1.32。本機 App／Runtime／設定與服務均未更新；macOS Installer 依 Windows-first 流程待後續處理。

- Repository Owner 後續明確要求「Publish fabDev 0.1.32，本機不要更新」。同一 Release ID `423122317` 於 `2026-10-25T03:30:28Z`（Asia/Taipei 2026-10-25 11:30:28）發布為 `draft=false`、`prerelease=false` 的 Windows-first Latest Stable；版本、Annotated Tag／Commit、Manifest 固定 `publishedAt` 與 7 個 Asset ID／大小／digest 均與已驗證 Draft 相同，未重建 Binary。
- Publish 後全部 7 個 Assets 由未登入公開 URL 重新下載並回應 HTTP 200，通過逐位元、GitHub size／digest、個別與總 SHA-256、兩份 Manifest 與 Latest 固定入口一致性驗證。Release／Latest 頁為 HTTP 200，Latest Manifest 只列 Windows x64；前版 v0.1.31 Assets 與獨立 Runtime catalog-v5 的 Release ID／Asset ID／大小／digest 均不變，沒有殘留 Draft。安裝／更新程序未變，沿用既有人工驗收，本機 App／Runtime／設定／服務不更新；macOS 0.1.32 尚未打包或發布。

## 2026-10-25：PHP 四系列最新 Runtime 與 App 0.1.32 候選（Runtime 已發布）

- Repository Owner 要求清單中的所有 PHP 系列打包可用最新版，並進版 fabDev；後續明確限定「只打包上傳，本機不要更新」。本次在隔離工作樹同步 App 四個版本來源及 13 個 Cargo workspace 套件為 `0.1.32`，Protocol 維持 `44`；原開發工作區、已安裝 App／Runtime、全域 PHP 與既有服務不更新。
- macOS ARM64 與 Windows x64 同步提供 PHP `7.4.33`、`8.2.35`、`8.4.27`、`8.5.12`。macOS 新增清單缺少的 7.4／8.2 選裝建置來源；Windows 補齊 8.5，更新 8.4 來源。官方原始碼 SHA-256／PGP 完整 Fingerprint 與 Windows 官方 NTS ZIP SHA-256 均已固定及驗證。
- Windows PHP 8.5 OPcache 已內建，新增該版專用預設 ini，避免載入不存在的 OPcache DLL；舊版 Windows 與 macOS 既有設定保留。跨平台模板回歸涵蓋 7.4／8.2／8.4／8.5。Catalog v5 最低 App 使用 `0.1.32`，確保 Windows 8.5 使用修正後的設定；最低 Agent Protocol 仍為 `37`。
- 四個 Windows 實際封裝逐檔與已驗證官方 ZIP 一致，並在既有 Windows 11 VM 的獨立 TEMP 執行 CLI、GD／MySQLi／PDO MySQL／OPcache、PHP-CGI FastCGI 請求及程序／Port 清理；未安裝或更新 Windows App。Windows bundled PHP 8.2.35 的 receipt 已由實際 Package SHA-256 與 Catalog sequence `5` 補齊，恢復所有 bundled PHP receipt 必填的嚴格測試。
- 既有 macOS PHP 7.4 Archive 雖通過功能檢查，但實際發現 182 個相依 Mach-O 宣告最低 macOS 26，未通過 13.0 契約，已拒絕重用。四個 macOS Package 統一使用固定來源的 macOS 13 相依重新建置，不降低最低版本檢查。
- 完整 `pnpm test` 通過 Desktop 178、Release 24、Rust workspace 346、macOS Helper 10 項，共 558 項；7 項既有外部環境 Rust 測試 ignored。首次並行 Agent 測試因臨時 Port 重用競爭失敗，改為循序後通過；另同步 Catalog 測試中與實際 manifest 連動的 PHP 8.5 版本預期。
- 四個 macOS 實際 Archive 重新解壓後，CLI、PHP-FPM FastCGI、Nginx HTTP 與隔離服務清理均通過；共 123 個 Mach-O 為 ARM64，動態相依為可搬移或系統路徑，最低 macOS 13.0 檢查通過。`pnpm lint`、四個 App 版本來源／13 個 Cargo 套件版本一致性與 `git diff --check` 通過。
- Draft 階段已上傳 [catalog-v5](https://github.com/JimmyWon1028/fabdev-runtimes/releases/tag/catalog-v5)，Release ID `423105835`，當時為 `draft=true`、`published_at=null`。18 個 Assets 共 338,211,371 bytes：8 個 PHP Archive、8 份個別 SHA-256、完整 Catalog v2 與 `SHA256SUMS`。全部重新下載並通過 GitHub size／digest、逐位元、個別及總 SHA-256、Catalog 驗證；完整 Catalog 14 項中，6 個 MariaDB／Node.js 項目的完整資料不變，公開 Latest v4 的既有 Asset ID／大小／digest 不變。
- Catalog sequence `5`，最低 App `0.1.32`、Protocol `37`；`generatedAt=2026-10-25T02:31:19Z`、`expiresAt=2027-10-25T02:31:19Z`，Catalog SHA-256 `fa94eef2ec10464ee6d5e95289f3385ebc38737c6bf8b97c839cf55468dff9e2`。完成後再次核對原工作區完整 diff、已安裝 PHP 清單、全域 `8.2.35`、PHP ini 與 7.4／8.2 FPM PID 檔，均與工作前相同。
- 打包上傳階段未製作 App Installer／Community DMG、啟動 Windows App CI、提交／推送或 Publish；後續 Runtime Publish 依下列 Repository Owner 明確授權執行。App 0.1.32 仍為隔離工作樹候選，公開 App Latest 仍為 `v0.1.31`。
- Repository Owner 後續明確要求「Publish catalog-v5，本機不要更新」。同一 Release ID `423105835` 於 `2026-10-25T02:47:33Z`（Asia/Taipei 2026-10-25 10:47:33）發布為 `draft=false`、`prerelease=false` 的 Latest。Tag `catalog-v5` 指向 Runtime 倉庫原定 Commit `487aebf51a62dfc6330417483a8da09f9babd6f7`；18 個 Asset ID／大小／digest 與已驗證 Draft 相同，未重建或覆蓋 Package。
- Publish 後 18 個 Assets 全部由未登入公開 URL 重新下載，均為 HTTP 200，逐位元、GitHub digest、大小、8 份個別及總 SHA-256、完整 Catalog 驗證通過；Latest Catalog 與已驗證候選逐位元一致，Release 與 Latest 頁為 HTTP 200。6 個 MariaDB／Node.js 項目資料及 catalog-v4 的既有 Asset ID／大小／digest 不變；沒有殘留 Draft Release。本機 App／Runtime、全域 PHP、設定及服務均未更新。

## 2026-10-25：macOS 開發啟動工具鏈修正（未打包、未發布）

- Repository Owner 重新執行一般 `pnpm dev` 時，Agent 的 bundled SQLite C 編譯在 `cc-rs` 失敗。已用相同預設 `cc`、ARM64 與最低版本參數重現 `stdio.h file not found`：PATH 的 `cc` 來自 Command Line Tools，而目前有效的 SDK／工具鏈由 Xcode 提供。前次啟動驗證額外注入 `SDKROOT`／`CC`／`CXX`／`MACOSX_DEPLOYMENT_TARGET`，因此沒有涵蓋一般命令的環境。
- `scripts/run-tauri.sh` 現在只於 macOS `dev` 初始化未指定的 SDK、C／C++ 編譯器與最低版本：前三者透過同一套 `xcrun --sdk macosx` 取得，最低版本沿用 App 契約 `13.0`；明確提供的環境變數原樣保留。設定會傳給 Agent 與 Desktop 的 native dependency build。未更改全域 Xcode 選擇、Windows／Linux 開發行為或 `build` 打包模式。
- 新增啟動腳本回歸，涵蓋 macOS 預設、含空白路徑、保留自訂工具鏈／最低版本、Linux／Windows 及 macOS build 模式；原腳本在預設案例失敗，修正後 24 項 Release／啟動契約測試全數通過，Shell 語法及 `git diff --check` 通過。
- 清除外部 SDK／編譯器／最低版本覆寫後，以隔離資料目錄實際執行 `pnpm dev --no-watch`：Agent 與 Desktop 編譯、程序啟動、Agent Protocol `44` Ping、已安裝全域 PHP `8.2.35` 查詢通過。SQLite build output 確認使用目前 Xcode clang、SDK 與 `13.0`。臨時頁面關閉自動服務啟動；測試程序、Socket、1420 Port 與資料均已清理，原有 DNS／Nginx 保持運行。這是啟動與 IPC 驗證，不宣稱原生視窗畫面驗收。
- 本次僅修改開發啟動腳本、相關測試及本節紀錄，保留所有先前未提交內容；未重新建置 Runtime、製作 App 發行包／DMG／Installer、提交、推送或發布。

## 2026-10-25：PHP 8.2.35 跨平台來源更新（未打包、未發布）

- macOS ARM64 與 Windows x64 的 bundled PHP 8.2 來源同步從 `8.2.33` 更新為 `8.2.35`。macOS 建置腳本預設與明確 profile 使用 `php-modern`、shared OPcache 及 PHP 8.2 內附 IMAP 原始碼；保留明確指定 `8.2.33` 的既有建置能力。Windows bundled 與線上 Runtime 建置來源統一為官方 VS16 x64 NTS ZIP。未修改 App 版本、Agent Protocol、PHP 設定模板或服務管理邏輯。
- 已實際下載官方原始碼、GPG 簽章與 Windows ZIP。原始碼 SHA-256 為 `5737b98601fe5ab1b8c5db0c82ed3158acb9283ed3081ffe2faffb9ac81455e6`，簽章完整 Fingerprint `E60913E4DF209907D8E30D96659A97C9CF2A795A` 驗證通過；Windows ZIP SHA-256 為 `798ffa4b9ce22a820d57048e9695df7245bf917ed067917f256942a10918a8cc`，ZIP 完整性、CLI／CGI、GD／MySQLi／PDO MySQL／IMAP／OPcache 的 x64 PE 架構均通過。
- 回歸涵蓋兩平台來源版本與雜湊一致、建置預設 profile、拒絕未固定驗證資料的版本、拒絕把舊版 descriptor 或錯誤雜湊套用為新版，以及 `8.2.33`／`8.2.35` 並存時選用較新 patch。PHP 8.2 擴充路徑更新案例改為 `8.2.33 → 8.2.35` 並確認保留自訂記憶體設定；Managed／System MariaDB Socket 自動切換案例改用 `8.2.35` fixture。
- 完整 `pnpm test` 通過 Desktop 178、Release 契約 23、Rust workspace 345、macOS Helper 10 項，共 556 項，另有 7 項既有外部環境 Rust 測試維持 ignored；最後補強的測試另重跑 Release 23 與 Services 83 項通過。`pnpm lint`、Shell／Node 語法、Cargo format 及 `git diff --check` 通過。首次受限 sandbox 的 IPC Socket 測試被拒絕，於允許隔離測試 Socket 後重跑完整測試通過。
- Windows bundled manifest 的 `packageSha256`／`catalogSequence` 暫為 `null`：新版 fabDev Runtime Package 尚未建立，不得沿用 `8.2.33` 的 receipt。既有 preparation 檢查維持嚴格拒絕缺少 Package SHA-256 的候選；後續取得打包授權並產生、驗證實際新版 Package 後，必須補齊真實 receipt 才能準備 Windows Installer。
- 初次修改只完成來源設定與測試，未產生新版 Runtime，卻已將 `pnpm dev` 讀取的 bundled manifest 指向 `8.2.35`，造成啟動前的 preparation 回報 `Bundled Runtime source is incomplete`。Repository Owner 後續明確授權建置本機 PHP 8.2.35 開發 Runtime，仍不製作 App 發行包／DMG／Installer 或發布；本輪依此補齊 macOS 開發產物，未加入舊版 fallback 或更動啟動程式。
- 本機 `artifacts/php-8.2.35-macos-arm64-dev.tar.gz` 為 41,220,685 bytes、SHA-256 `11bde8b92c72f80e461928be8e8c40e575ecdb785fc8f656c7623d722c96d417`；183 個 Mach-O 檔案均為 ARM64，動態相依僅使用可搬移路徑或系統 Library。CLI、Imagick PNG、IMAP、Tidy、OPcache、PHP-FPM 真實 FastCGI 請求、隔離 Nginx HTTP 回應 PHP `8.2.35` 及停止後 Port 釋放均通過。四個實際 bundled Archive 的 descriptor、大小與 SHA-256 通過，啟動資源已重新準備。
- 以獨立資料目錄、測試 identifier 與關閉自動服務啟動的暫時頁面，實際執行 `pnpm dev --no-watch`：Desktop 編譯及程序啟動、安裝並選用 `8.2.35`、Agent Protocol `44` Ping／Runtime 查詢，以及安裝後 CLI 的 Imagick／IMAP／MySQLi／PDO MySQL／OPcache 載入均通過。未取得該 CLI 開發程序的原生視窗檢視，不宣稱畫面驗收。測試 Desktop／Agent、Socket、1420／18084 Port 與臨時頁面／資料已清理，原有 DNS／Nginx 程序保持運行。
- 新增產物只供本機 macOS 開發，保留在 ignored 目錄；未製作 App 發行包、Community DMG、Windows Installer 或公開 Runtime Catalog，未提交、推送或發布。Windows 目前仍只有來源設定與靜態／共用回歸驗證，尚未建置 PHP 8.2.35 Runtime 或驗證 PHP-CGI／Windows 實機；bundled receipt 仍依上列 Gate 待補。
- Repository Owner 後續在一般開發模式觀察到站點仍回報 `8.2.33`。即時確認新版已安裝，但開發啟動沿用同為 Protocol `44` 的既有 Agent `0.1.30`，健康服務的 StartAll 為既有冪等操作，因此舊 PHP-FPM 不會因新版檔案出現而替換；全域選擇也保留 `8.2.33`。依本次升級範圍，透過既有 Agent 操作重新套用 PHP 8.2 的原有 180 秒設定，只重啟該 pool，並將同系列全域 PHP 切至 `8.2.35`。現有站點 HTTP 200／PHP `8.2.35`、新 master 實際執行檔路徑及全域 CLI 均已驗證；PHP 7.4 與 DNS／Nginx 程序保留，未修改站點程式或啟動規則。

## 2026-10-19：Sites 改用單一專案路徑（未發布）

- Repository Owner 明確要求取消 Web Root 欄位，使用專案路徑即可。Sites 新增／編輯表單與清單移除 Web Root，新增、編輯及 Desktop 匯入直接以專案路徑作為網站根目錄；三種語言的操作說明與移除確認同步更新。
- Core 預設直接使用專案路徑，不再依 `public/index.php` 或 `public/index.html` 自動切換；新掃描的 Site Home 項目採同一預設。既有儲存設定與重新掃描的既有 Site 保留原設定；不批次改寫現有網站根目錄。既有 Protocol／SQLite／匯出入格式與 CLI 的相容性欄位保留。
- 針對性驗證通過 Desktop 178、Core 48、Agent 67、CLI 3、Sites 7 項測試，另有 2 項 Agent 外部 Runtime 測試依設計 ignored。涵蓋 PHP／HTML `public` 入口不再自動切換、舊設定重新掃描保留、macOS／Windows 的新增／編輯及失敗後重試；typecheck、相關 Rust Clippy 與格式檢查通過。
- 以隔離暫存資料、實際設定產生器及既有 Nginx／PHP 8.2 Runtime 驗證 Start → HTTP／PHP → Stop：專案目錄與 `public` 各有不同入口／靜態內容，實際回應確認預設使用專案目錄；程序群組退出、HTTP Port 可重新監聽、無殘留 PID／PHP Socket。此驗證未使用或變更已安裝 Helper／系統入口。
- 實際 Vue 畫面以範例資料確認新增／編輯表單與清單均無 Web Root，編輯儲存成功；不視為已安裝 Tauri App 或 Windows 實機驗收。暫時畫面與服務驗證程式均已移除。
- 本輪不進版、不重新打包、不推送 CI 或發布；保留前一項取消局網分享及工作區原有修改。

## 2026-10-19：取消局網分享（未發布）

- Repository Owner 明確要求移除整個局網分享功能。Sites 的分享按鈕、狀態、fabDev Connect 位址、分享篩選與排序，以及分享狀態載入／保存均移除；保留 PHP、HTTPS、Site Home、搜尋與其他 Site 操作。
- CLI 移除 `share`、`unshare`、`lan-share`、`stop-share`。Agent 移除分享啟動實作，舊版 `StartLanShare` 請求固定回覆 `lan_share_removed`，不建立 Listener；查詢／停止與既有清理能力保留，Protocol `44`、資料格式與兩平台行為維持一致。
- 三種語言的內建操作說明、Dashboard 文案、中英文 README 與架構文件同步更新。此修改不涉及進版、打包、CI 或發布，既有 Stable 與 Release Assets 未改變。
- 針對性驗證通過 Desktop 174、Agent 67、CLI 3 項測試，Agent 另有 2 項外部 Runtime 測試依設計 ignored；Desktop typecheck、Agent／CLI Clippy、Cargo format 與 `git diff --check` 通過。隔離 Agent 實際 IPC 的 Ping → 拒絕分享啟動 → 空分享狀態 → Stop → Shutdown 通過，程序退出、Socket 移除及全部測試 Port 可重綁均已確認。
- 使用實際 `SitesView.vue` 與範例資料於瀏覽器驗證 Blueprint 淺色／深色畫面、手動加入篩選、搜尋無結果與清除條件；這是前端畫面驗證，不代表已安裝 Tauri App 或 Windows 實機驗收。暫時預覽檔已移除，未修改安裝或更新流程。

## 2026-10-14：0.1.31 macOS ARM64 同版補發布

- Repository Owner 明確授權「重新打包並補發布」。使用隔離 detached worktree 與既有 Annotated Tag `v0.1.31` 的 Commit `827c6d371d9afe7250290c00ee331f6076a75339`，未修改程式碼、版本或 Tag。
- 相較 `v0.1.30`，bundled Runtime manifest、descriptor 模板、建置與封裝腳本均未變。前版 DMG 的 GitHub digest、SHA-256 與 Disk Image checksum 通過；dnsmasq 2.93、Nginx 1.30.4、PHP 7.4.33／8.2.33 的 descriptor SHA-256、大小及 Archive 均與前版 DMG 逐位元一致，直接重用，未重新執行 Runtime 原始碼建置。
- 固定 Tag 的完整測試通過 Desktop 171、Release 21、Rust 342、macOS Helper 10 項，共 544 項，7 項 Rust 外部環境測試維持 ignored；`pnpm lint`、`git diff --check`、Tag Commit 與原始碼無變更檢查通過。
- DMG 為 100,639,401 bytes，SHA-256 `b3133c04a80df8fa7683be436efe508bcd3240d64158afd33d3060cd67d2bf9d`。`hdiutil verify`、外部 checksum、28 個內部 checksum、App／CLI／Agent `0.1.31`、Desktop／Agent／CLI／Helper 的 ARM64／macOS 13.0／ad-hoc 簽章及無 Homebrew dylib 依賴均通過；四份 Runtime Archive 與基線逐位元一致，其中 369 個 Mach-O 檔案均為 ARM64。
- 補版只新增 macOS DMG 與個別 checksum，替換跨平台 `SHA256SUMS`、App Manifest、Stable Manifest 並更新 Release Notes。既有 Windows Installer、Connect 與其個別 checksum 的 Asset ID／大小／digest 未改變；Release ID `411755050`、Tag／Commit、GitHub `published_at=2026-10-13T14:19:20Z` 與 Manifest `publishedAt=2026-10-13T14:10:47Z` 均維持原值。
- 全部 9 個 App-only Assets 共 151,351,876 bytes，已由未登入公開 URL 再次下載並與發布集合逐位元一致；GitHub size／digest、三份個別與總 SHA-256、兩份 Manifest 逐位元一致性均通過。Manifest 均為 1,421 bytes、SHA-256 `e7a2d62ecfa9a00bd2f2888c29974f868881a6a8a722dad4810f808f67f1ef9a`，同時且只列 Windows x64 與 macOS ARM64 Installer。Latest Release／Manifest 為 HTTP 200，macOS DMG Range 為 HTTP 206；沒有殘留 Draft Release。
- 安裝／更新流程未變，依規則沿用既有人工驗收，不重新安裝或移除；Windows VM 測試程式保持不變。線上 Runtime Package／Catalog 未修改。中英文 README 與發布紀錄已同步為補齊 macOS，保留本機修改。

## 2026-10-13：0.1.31 Windows-first Stable Publish

- 修正 Windows Sites 啟用 HTTPS 時，Helper 錯誤查找 `FabDev/config/tls/ca.crt` 的問題；與 Core 的 Windows Application Data 路徑一致，改為 `FabDev/data/config/tls/ca.crt`。保留受管路徑、憑證格式與 Subject 驗證，Sites 操作與排版未變。
- Windows x64 Helper 11 項測試與 Clippy 通過；新增正確受管路徑及拒絕受管目錄外憑證的兩項回歸測試。將生產程式碼回復舊路徑時，正確路徑測試確實失敗。
- Repository Owner 在 Windows 11 VM 透過 App 啟用 HTTPS 成功，`adminer.test` 與 `lysm.test` 的 HTTP／HTTPS 均實際回應 200。Windows curl 使用 `--ssl-revoke-best-effort` 容許本機 CA 缺少 CRL distribution point，仍驗證 CA 與網域。後續再次確認 `adminer.test` HTTP／HTTPS 200；依 Repository Owner 指示保留 VM 測試程式、修正版 Helper、CA 信任與已啟用的 `adminer.test`。
- Repository Owner 要求打包及進版，四個正式 App 版本來源與 Cargo lock 的 13 個 fabDev 套件已同步為 `0.1.31`，Agent Protocol 維持 `44`。Repository Owner 已明確授權提交及推送，候選來源 Commit `827c6d371d9afe7250290c00ee331f6076a75339` 已推送至 `main`；後續已完成 Tag、Windows-first Draft 與 Publish。
- `0.1.31` 完整 `pnpm test` 通過 Desktop 171、Release 規則 21、Rust workspace 342、macOS Helper 10 項，共 544 項；7 項 Rust 外部環境測試維持 ignored。首次受限 sandbox 執行因測試 Socket 綁定被拒絕而失敗，允許該操作後重跑相同完整測試通過。`pnpm lint`、四個版本來源／13 個 Cargo 套件版本一致性及 `git diff --check` 通過。
- 單次 [Windows x64 CI Run `38400023307`](https://github.com/JimmyWon1028/fabdev/actions/runs/38400023307) 於 2026-10-13 20:48:23～20:56:05（Asia/Taipei，UTC+8）全部通過，包含前端、發布契約／NSIS 靜態檢查、PHP FastCGI worker pool、MSVC workspace、兩項新增回歸測試、Connect 及 NSIS 建置。實際安裝包為 `fabDev_0.1.31_x64-setup.exe`；[Installer Artifact](https://github.com/JimmyWon1028/fabdev/actions/runs/38400023307/artifacts/11815410797) 與 [Connect Artifact](https://github.com/JimmyWon1028/fabdev/actions/runs/38400023307/artifacts/11815255984) 已上傳且未過期，保留至 2027-01-11 20:48:21（Asia/Taipei，UTC+8）。Artifact 壓縮包大小分別為 49,954,760 與 331,544 bytes，摘要分別為 `c875731509a746b38a4bedeed9176b713507b97d99074570f9221dbe51269f9f` 與 `c8932c3d31e4a727ca72de8226037fff93598a38859c91fec5f418a29d9cf0e5`；這些是 Artifact 壓縮包摘要，不是內部 EXE 的個別 checksum。
- Repository Owner 於 2026-10-13 回報此候選「結果ＯＫ」，`0.1.31` Windows CI Installer 的 Repository Owner Gate 已通過。後續發布準備沿用同次已測試 CI 的 Installer／Connect，不重新建置 Binary；候選程式碼固定為 `827c6d371d9afe7250290c00ee331f6076a75339`。
- Windows-first Draft 的 7 個 App-only 資產已在本機準備完成；原始 CI ZIP 的 GitHub digest／大小、個別與總 SHA-256、兩份 Manifest 逐位元一致性及 Windows x64 平台邊界均通過。Installer 為 49,961,469 bytes、SHA-256 `ef6f86ce1277a9762057efafb678b66ef341ac4b888645be3bd0e5208704ae0e`；Connect 為 747,520 bytes、SHA-256 `f6808bb01999b92f379484d7644d99128054444224abe7521dc6ee793253b37e`。固定 Manifest `publishedAt=2026-10-13T14:10:47Z`（台北時間 2026-10-13 22:10:47）；Installer 內 Desktop FileVersion 為 `0.1.31.0`，Desktop／Agent／Helper／Connect 均為 x64，Helper 含正確 CA 路徑。Repository Owner 已明確要求 Publish，後續依發布規格完成 Gate 紀錄提交／推送、固定候選 Tag、Draft、資產驗證與 Windows-first Stable 發布。
- Gate 紀錄 Commit `311fd47` 已推送。Annotated Tag `v0.1.31` 的 Tag Object 為 `64843c36ccfd85f9be35dbe9764a356a3dd9399b`，固定指向已測試候選 Commit `827c6d371d9afe7250290c00ee331f6076a75339`。Draft Release ID `411755050` 的 7 個資產已重新下載驗證，之後於 `2026-10-13T14:19:20Z`（台北時間 2026-10-13 22:19:20）發布為 `draft=false`、`prerelease=false` 的 Latest Stable；Manifest 的固定 `publishedAt` 維持 `2026-10-13T14:10:47Z`。
- Publish 後全部 7 個 App-only Assets 共 50,711,357 bytes，已由未登入公開 URL 再次下載，GitHub size／digest、逐位元、個別與總 SHA-256、兩份 Manifest 逐位元一致性與僅列 Windows x64 Installer 的契約均通過。Release ID、Tag／Commit、Asset ID／大小／digest 均未改變；Latest Release 公開頁面與 Latest Manifest 回應 HTTP 200，全部 Asset 公開下載回應 HTTP 200。沒有殘留 Draft Release。
- Windows-first Publish 當時只先提供 Windows x64，尚未補入 macOS Asset，當時最新可用 macOS DMG 為 `0.1.30`；之後已依 2026-10-14 同版補發布流程加入 macOS。安裝／更新程序與線上 Runtime Package／Catalog 均未修改。

## 2026-10-11：0.1.30 Windows-first 候選、Draft 與 Stable Publish

- Repository Owner 要求打包及進版，接續工作區已保留的 `0.1.30` 版本修改；四個正式 App 版本來源與 13 個 Cargo workspace 套件版本一致，Rust 與 TypeScript Agent Protocol 同為 `44`。本次候選包含下列既有未發布的穩定性、效能及 HTTP／HTTPS 修改。
- 開始準備時，GitHub 即時查詢確認公開 Latest 為 `v0.1.29`，遠端 `main` 為 `8d1287257e4cac9719000f58f5ec10e4cf291f4c`，尚無 `v0.1.30` Tag；本機保留 5 個未推送提交及既有工作區修改。
- 完整 `pnpm test` 通過 Desktop 171、Release 規則 21、Rust workspace 342、macOS Helper 10 項，共 544 項；7 項需外部環境的 Rust 測試維持 ignored。首次受限 sandbox 測試因無法綁定 fixture 的 loopback Port／Unix Socket 失敗，允許該操作後重跑完整測試通過。`pnpm lint`、`pnpm build` 與 `git diff --check` 通過；本機建置驗證不代表已產生 Windows Installer 或通過 Windows 實機驗收。
- Repository Owner 已授權本次提交及推送，Windows x64 候選由既有 GitHub CI 建置；候選準備階段未建立 Tag／Draft 或 Publish。macOS DMG、線上 Runtime Package 與 Catalog 均未重新打包或發布。
- 後續已完成提交並推送：候選來源 Commit `199de77179fb6589d4147017c4dbf9ea55c98e2f`，單次 [Windows x64 CI Run `38145308337`](https://github.com/JimmyWon1028/fabdev/actions/runs/38145308337) 全部通過，包括前端、發布契約／NSIS 靜態檢查、PHP FastCGI worker pool、Rust workspace 檢查與測試、Connect 及 NSIS 建置。實際安裝包為 `fabDev_0.1.30_x64-setup.exe`；[Installer Artifact](https://github.com/JimmyWon1028/fabdev/actions/runs/38145308337/artifacts/11704912236) 與 [Connect Artifact](https://github.com/JimmyWon1028/fabdev/actions/runs/38145308337/artifacts/11705061876) 已上傳並確認未過期。GitHub Artifact 壓縮包大小分別為 49,943,028 與 331,491 bytes，摘要分別為 `c21cfbc1f9ca6f68e096d73095fceb50b88564235c526893b15b3badc77c83c4` 與 `0a95f63279dce8873c46258923a456d75ec5a6f1db1e95a97a26b199befb4f97`；這些是 Artifact 壓縮包摘要，不是內部 EXE 的個別 checksum。
- Repository Owner 於 2026-10-11 明確回報「測試通過」，Windows 候選實機 Gate 已通過。安裝／移除腳本及 Windows Helper 相較 `v0.1.29` 未變，既有安裝程序人工驗收依規則沿用，不重跑未受影響的完整 Runtime 流程。已確認後續僅修改進度文件，候選程式碼仍為 `199de77179fb6589d4147017c4dbf9ea55c98e2f`。
- Repository Owner 隨後確認建立／推送 Tag、建立 Windows-first Draft 及上傳 7 個 App Assets。Annotated Tag `v0.1.30` 固定在已測試的 Commit `199de77179fb6589d4147017c4dbf9ea55c98e2f`，Tag Object 為 `20c2214220edf290fb42509dfa4191da2a196c6b`。直接使用同次 CI 已通過實機 Gate 的 Installer／Connect，未重跑 Windows CI、重建 Binary 或處理 Runtime Release。
- [Windows-first Release](https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.30) 的 Draft 階段已完成，Release ID `409718160`，當時為 `draft=true`、`prerelease=false`、`published_at=null`。7 個 App-only Assets 共 50,699,626 bytes，已全部重新下載，並通過 GitHub digest、大小、逐位元比對、個別與總 SHA-256、兩份 Manifest 一致性，以及只列 Windows x64 Installer 的契約驗證。Installer／內部 Desktop 實際版本均為 `0.1.30`；Desktop、Agent、Helper 與 Connect 為 Windows x64，NSIS 內容完整性及 bundled Runtime manifest 均通過。
- Installer SHA-256 為 `bd976db378981a2b49232f74623fd8ab74437815e76e141731cb9d78314f267f`，Connect 為 `65a905e87537eda345c3870b156611fc9df707b456a9fd93244ab9998ceef5fb`。App／Stable Manifest 的固定 `publishedAt` 為 `2026-10-11T14:27:27Z`（台北時間 2026-10-11 22:27:27），Publish 時維持不變。
- Repository Owner 明確確認發布後，於 `2026-10-11T14:34:52Z`（台北時間 2026-10-11 22:34:52）Publish 為 Latest Stable；Release ID、Tag、Commit、7 個 Asset ID／大小／digest 及 Manifest 均未改變。全部 7 個 Assets 已從未登入公開 URL 重新下載，逐位元、GitHub digest、大小、個別與總 SHA-256、兩份 Manifest 與 Latest Manifest 一致性均通過；Latest Release／Manifest 為 HTTP 200，Installer Range 為 HTTP 206。此版只先提供 Windows x64，未補 macOS，也未重新打包或發布線上 Runtime Package／Catalog。發布完成後盤點確認沒有殘留 Draft Release。

## 2026-10-11：0.1.30 macOS ARM64 同版補發布

- Repository Owner 要求發布 macOS 並明確授權「重新打包」。從 Annotated Tag `v0.1.30` 的 Commit `199de77179fb6589d4147017c4dbf9ea55c98e2f` 建立隔離 detached worktree，未修改程式碼、版本或 Tag。
- Bundled Runtime manifest、descriptor 模板、建置及封裝腳本相較 `v0.1.29` 未變。前版公開 DMG 的 GitHub digest 與 SHA-256 通過；dnsmasq 2.93、Nginx 1.30.4、PHP 7.4.33／8.2.33 的 descriptor SHA-256、大小及 Archive 均與該 DMG 逐位元一致，直接重用，未重新編譯 Runtime。
- 固定 Tag 的完整測試通過 Desktop 171、Release 21、Rust 342、macOS Helper 10 項，共 544 項，7 項 Rust 維持 ignored；`pnpm lint`、`git diff --check` 及原始碼無差異檢查通過。首次建置缺少 SDK headers，明確指定既有 macOS 13.0 契約、Xcode SDK／clang 後建置成功，未改原始碼或封裝設定。
- DMG 為 100,649,205 bytes，SHA-256 `ef7828793de64c48e408255984a068ebf225432faa745e21a7b958aeaca62759`。`hdiutil verify`、全部內部 checksum、App／CLI／Agent `0.1.30`、Desktop／Agent／CLI／Helper ARM64／macOS 13.0 相容性及 ad-hoc codesign 均通過，四份 bundled Runtime 與前版一致。
- 補版只新增 DMG 與個別 checksum，替換 `SHA256SUMS`、App／Stable Manifest 並更新 Release Notes。Windows Setup／Connect 及其個別 checksum 的 Asset ID／大小／digest 未變；Release ID `409718160`、Tag／Commit、GitHub `published_at=2026-10-11T14:34:52Z` 與 Manifest `publishedAt=2026-10-11T14:27:27Z` 均保持不變。
- 9 個 App-only Assets 共 151,349,949 bytes，已從未登入公開 URL 全部重新下載，逐位元、GitHub digest／大小、三份個別及總 SHA-256 全部通過。App／Stable Manifest 各為 1,421 bytes，逐位元相同，SHA-256 `bf1e7f75082ff949625ab3a178bfa62ad5f2617de9acee46b3dc8ee7b4df8e48`，同時且只列 Windows x64 與 macOS ARM64 Installer。Latest Release、Latest Manifest 與 DMG 均回應 HTTP 200。安裝／更新／移除程序未變，沿用既有人工驗收；未處理線上 Runtime Package／Catalog。

## 2026-10-06 未發布：Sites 與 Proxy 同時提供 HTTP／HTTPS

- Repository Owner 明確指定相同定義：未啟用 HTTPS 時提供 HTTP；啟用後 HTTP、HTTPS 都直接回應內容，不強制轉址。Sites 保留兩種協定相同的 PHP／靜態內容路由，移除既有 HTTP 301；設定套用與診斷不再以轉址判定成功。
- Proxy 在清單「編輯」旁提供與 Sites 相同樣式及文案的「啟用 HTTPS／停用 HTTPS」按鈕。表單的「本機 HTTP Port」右側加入可修改的「本機 HTTPS Port」，預設在 HTTP Port 前加 4（3017 → 43017）；超過 65535 時需自行指定，已自訂的 Port 不隨 HTTP Port 修改而被覆蓋。左右標籤及輸入框頂端對齊，說明文字不拉伸另一欄輸入框。
- Proxy TLS 沿用 Nginx，但使用各自的 loopback 非特權 HTTPS Port，不占用 Sites 的 443。同一網域的 Site／Proxy 可依不同 Port 共存；HTTP 與 HTTPS 都直接回應。HTTPS 需要 Web services 運行，沿用 fabDev CA，未修改 Helper、安裝程序或系統信任設定。
- Agent Protocol 更新為 `44`，避免 Desktop 沿用先前固定 443 的 Agent。`httpsPort` 可自行設定，停用 HTTPS 仍保存，匯出入與重啟保留；舊開發資料的 443 轉為新預設值。HTTPS Port 限制 1024–65535，不可與本身 HTTP、其他 Proxy 啟用的 HTTP／HTTPS、Web service 入口衝突。CLI 提供 `--https` 與選用的 `--https-port`。匯出格式仍為版本 3，相容版本 1、2。
- Nginx Route 更新先驗證設定，再等待實際 HTTP 回應中的 Route revision 穩定，避免新 Worker 第一次回應時舊 Worker 仍短暫接受 TLS。Proxy 停止時 TLS 回應 503；停用 HTTPS／移除時移除 Route。設定、憑證或資料保存失敗時回復原 Route／Proxy；保存錯誤不持有 Registry lock 等待 rollback。
- 目前驗證：Desktop 171、Release 21、Rust workspace 與 macOS Helper 10 項通過，7 項外部環境 Rust 測試維持 ignored；`pnpm lint` 通過。瀏覽器已驗證 3017 → 43017、自訂 HTTPS Port 保留，以及左右輸入框相同頂端與高度。此瀏覽器檢查僅驗證前端表單，未視為 Tauri／Agent E2E；macOS 隔離 Agent／Nginx／PHP 實測通過同網域 Site／Proxy 不同 HTTPS Port、CA／網域驗證、HTTP／HTTPS 直接回應、已占用 Port／無效私鑰回復、停止／停用／重啟／批次移除與清理；全部測試 TCP／UDP Port 可重綁，無殘留 fixture 程序或 Socket。
- 本次未進版 App、未重新打包、未推送、未執行 Windows CI 或發布，也未重建 Runtime Package／Catalog。工作區原有 `0.1.30` 版本修改保留；Windows 使用相同功能與契約，尚未實機驗證。

## 2026-10-04 未發布：PHP-FPM 狀態查詢效能

- 第六批確認 PHP-FPM pool 狀態原本逐版本查詢，忙碌／不回應的版本會累加等待時間，期間持有服務鎖。現在同一次查詢最多並行 4 個 pool，保留既有版本順序、每版本第一個啟用 Site、單次逾時、錯誤處理與服務鎖，不快取狀態或留下獨立背景工作。使用 workspace 已有的 `futures-util`，未新增套件版本。
- 新增 3 項回歸測試，涵蓋並行與回應順序、停用／重複 Site、缺少 Site 的版本、逾時與無效 JSON、超過 4 個版本的連線限制，以及取消時關閉全部進行中的查詢。舊碼未通過並行案例；三個不回應 pool 的 fixture 從約 1.513 秒降到 0.505 秒。
- macOS 修改前後使用相同 SHA-256 驗證通過的 PHP 7.4／8.2、Nginx 與 dnsmasq Archive，在隔離目錄量測實際 Agent。暫停本次 fixture 的兩組 PHP 程序時，三次狀態查詢的中位數由 1007.7 ms 降到 505.7 ms，約減少 50%；正常回應仍約 4～10 ms，此結果只代表多 pool 等待時的狀態查詢改善。恢復後兩版本狀態與 HTTP 200 正常，Start → HTTP/PHP → Stop → Shutdown 通過，無殘留服務程序、Port、PID 或 Socket。
- 完整 `pnpm test` 通過 Desktop 161、Release 規則 21、Rust workspace 334、macOS Helper 10 項，共 526 項，另有 7 項既有外部環境測試維持 ignored；`pnpm lint`、Agent 建置、前端 production build 與 `git diff --check` 通過。前端基線為 JS 363,890 bytes、CSS 169,256 bytes；本批未修改前端或宣稱安裝包縮小。
- 未變更版本、Agent Protocol、資料格式、UI、Runtime Archive 或啟停流程；Windows 維持既有略過 Unix PHP-FPM 狀態端點的行為。未打包、執行 Windows CI 或發布，Windows 實機流程未驗收。

## 2026-10-04 未發布：Proxy 與下載關閉邊界

- 第五批先重現成功 Shutdown 後仍可重新啟動 Proxy、登記新下載，以及等待已取消下載清理的重試收不到關閉通知。Proxy 新增／修改／移除與啟停現在共用既有生命週期操作鎖；Runtime 下載管理器在同一登記鎖內停止接受新工作、通知等待中的重試，並取消既有下載，避免關閉與工作登記交錯。
- 新增 4 項回歸測試，涵蓋關閉後 Proxy 啟動、跨管理器副本的新下載、等待清理的重試，以及已排隊等待登記鎖的下載。另確認 Shutdown 失敗時仍可重試 Proxy 啟動、下載不被取消；成功關閉保留使用者已保存的 Proxy 啟動偏好。一般下載取消／重試、已驗證套件及安裝流程維持既有行為。
- 完整 `pnpm test` 通過 Desktop 161、Release 規則 21、Rust workspace 331、macOS Helper 10 項，共 523 項，另有 7 項既有外部環境測試維持 ignored；`pnpm lint`、Agent 建置與 `git diff --check` 通過。
- macOS 隔離實測使用 SHA-256 驗證通過的既有 PHP 8.2、Nginx 與 dnsmasq Archive，以及本機下載 fixture。PHP 回應 HTTP 200；Proxy Start → HTTP 200 → Stop → restart 通過，下載取消後可立即重試且開始傳輸。同一 IPC 連線的 Shutdown 取消進行中的下載，後續新下載、單一與全部 Proxy 啟動均被拒絕，沒有新增下載連線；結束後無殘留服務程序、Port、PID 或 Socket。
- 本批只修改 Agent 關閉協調與測試，未變更版本、Agent Protocol、資料格式、UI 或 Runtime Archive；未打包、執行 Windows CI 或發布，Windows 實機流程未驗收。

## 2026-10-04 未發布：Runtime 與服務操作協調

- 第四批先重現 PHP Runtime 移除與 Site 切換的競態：Site 暫時改用另一版本、尚待套用設定時，原 Runtime 會被誤判為未使用而刪除；切換失敗後 Registry 雖已回復，Runtime 卻不存在。另重現 Shutdown 成功後，排隊的全域 PHP 切換仍可修改 `current`。
- Agent 現在以既有操作鎖延伸協調 Site、Runtime 安裝／切換／移除、Terminal 整合，以及相關 PHP／MariaDB 設定與服務啟停，涵蓋完整操作與失敗回復。會產生 PHP 設定檔的讀取也納入協調，避免與 Runtime 交易交錯；成功 Shutdown 後拒絕後續這些操作，關閉失敗仍保留重試能力。Ping、狀態查詢、下載進度與取消不取得此生命週期鎖；狀態查詢仍沿用原有服務鎖。
- 新增 2 項回歸測試，涵蓋失敗切換回復後保留使用中的 Runtime、移除已不使用的 Runtime，以及關閉後保留全域版本；既有操作鎖測試另改為驗證實際下載進度查詢與取消成功。完整 `pnpm test` 通過 Desktop 161、Release 規則 21、Rust workspace 327、macOS Helper 10 項，共 519 項，另有 7 項既有外部環境測試維持 ignored；`pnpm lint`、Agent 建置與 `git diff --check` 通過。
- macOS 隔離實測使用 SHA-256 驗證通過的既有 PHP 7.4／8.2、Nginx 與 dnsmasq Archive。PHP-FPM 設定重啟故障期間，全域 PHP 切換會等待回復完成，Ping 仍回應；回復後切換成功，原 Site 持續回應 HTTP 200。PHP 安裝、切換、移除未使用版本與拒絕移除使用中版本均通過。同一 IPC 連線的 Shutdown 後，Runtime 切換、MariaDB 啟動與 StartAll 均被拒絕；Start → HTTP/PHP → Stop 後無殘留程序、Port、PID 或 Socket。
- 本批只調整 Agent 操作協調與測試，保留既有 Runtime 安裝／回復步驟及 MariaDB Socket 自動切換邏輯；沒有變更版本、Agent Protocol、資料格式、UI 或 Runtime Archive，未打包、執行 Windows CI 或發布，Windows 實機流程未驗收。

## 2026-10-04 未發布：PHP-FPM 失敗回復與 Site Home 寫入減量

- 第三批重現 PHP-FPM 逾時設定重啟失敗後，停止程序已清除「應啟動」狀態，導致回復原設定時跳過服務恢復。儲存流程現在保留操作前的啟動狀態；若已開始重啟，失敗後會還原原設定、重新清理並嘗試恢復該版本服務，同時保留套用與回復錯誤。未啟動的版本不因儲存而啟動，原本不存在的設定檔也不因失敗而留下。
- Site Home 原本在比對內容前就刪除並重建資料列，且每次掃描都重寫相同目錄設定。回歸測試以 10 個 Home Site 連續掃描 10 次，重現 210 次不必要的資料列異動；現在相同內容跳過 Registry 替換，目錄設定只在值改變時更新，該案例降為 0 次異動。保留既有 LAN Share 同步、資料夾新增／移除、linked Site 與實際變更的服務套用流程。
- 新增 4 項 Rust 回歸測試，先確認舊碼失敗再修正。完整 `pnpm test` 通過 Desktop 161、Release 規則 21、Rust workspace 325、macOS Helper 10 項，共 517 項，另有 7 項既有外部環境測試維持 ignored；`pnpm lint`、Agent 建置與 `git diff --check` 通過。
- macOS 隔離實測使用已驗證 SHA-256 的既有 Runtime Archive，在暫存 PHP-FPM 執行入口注入只對新逾時值啟動失敗的故障；設定自動恢復為 180 秒且 HTTP 回到 200，不需手動啟動，之後重試 200 秒成功。實際 Agent 的 Site Home 重複掃描也確認零資料列異動，新增／移除資料夾與剩餘 PHP Site 正常。PHP 設定重啟、並行 Site 修改、關閉邊界與 Start → HTTP/PHP → Stop 通過，無殘留程序、Port、PID 或 Socket。
- 本批未變更 UI、Agent Protocol、資料格式、Runtime Archive 或發布設定；未打包、執行 Windows CI 或發布，Windows 實機流程未驗收。

## 2026-10-04 未發布：Site 操作一致性與背景 Log 維護

- 第二批先以可控制交錯順序的測試重現 Site 修改競態：一個 PHP 切換失敗回復時，會覆蓋另一個已回報成功的修改，使 Registry 與 Nginx 設定不一致；同時進行的 Site 編輯也可能誤用尚未提交的 PHP 版本。Agent 現在將 Site Home 同步、Site 修改、相關 LAN Share 及 Web 服務啟停的完整操作序列化，涵蓋資料更新、套用設定及失敗回復。Ping、狀態查詢與下載取消不取得這個操作鎖。
- 關閉邊界另重現 Shutdown 已成功，但排隊的 Site 請求仍繼續套用設定。現在成功 Shutdown 後會拒絕後續排隊的 Site／Web 服務操作；關閉失敗則保留原操作與重試能力，重複 Shutdown 仍可成功回應。
- 原本 Log 輪替只由服務啟動或 `GetStatus` 觸發，沒有 Desktop 輪詢時可能持續增長。Agent 現在於 Unix Socket 與 Windows Named Pipe 服務迴圈使用共用背景維護，每 60 秒排程檢查，沿用既有節流、20 MiB 上限與 7 份保留設定。Log 檢查錯誤不終止 Agent；等待服務鎖時不阻塞 Ping 或 IPC listener 的關閉，維護工作也隨 Agent 結束。
- 新增 8 項 Rust 回歸測試。完整 `pnpm test` 通過 Desktop 161、Release 規則 21、Rust workspace 321、macOS Helper 10 項，共 513 項，另有 7 項既有外部環境測試維持 ignored；`pnpm lint`、Agent 建置與 `git diff --check` 通過。
- macOS 隔離實測同時送出失敗的 PHP 7.4 切換與成功的 Site 編輯，確認 Registry、設定與 PHP 8.2 HTTP 200 一致；沒有 `GetStatus` 輪詢時，啟動後建立的 20 MiB Log 在背景週期正常輪替，期間 PHP 持續回應 HTTP 200。最終版另通過同一 IPC 連線依序送出 Shutdown、StartAll，確認後者被拒絕；PHP 儲存／重啟、故障回復及 Start → HTTP/PHP → Stop 也通過，無殘留程序、Port、PID 或 Socket。
- 本批只修改 Agent 操作協調與 Log 維護，不變更 Agent Protocol、資料格式、Runtime 內容或 UI；未打包、執行 Windows CI 或發布，Windows 實機流程未驗收。

## 2026-10-04 未發布：設定儲存與編輯保護

- 第一批穩定性改善限於已重現的問題。`save_php_ini` 在寫入、產生設定、驗證、停止或重啟失敗後，會嘗試還原原始及產生的設定檔；若已開始重啟，先重新清理該版本的服務，再恢復原設定。回復失敗時同時保留原始及回復錯誤，未啟動的 PHP 版本不會因儲存而啟動。
- PHP 設定在關閉編輯器、切換版本、離開頁面或以 ERP 參數覆蓋未儲存內容前，要求確認放棄修改；PHP-FPM 逾時與 Windows FastCGI worker 設定各自追蹤儲存狀態。MariaDB 設定與設定檔在離開頁面、重新整理或套用 ERP 參數時同樣保護草稿，背景載入及延遲回應也不會覆蓋新的編輯。儲存失敗保留草稿，儲存其中一組設定不會清除另一組的未儲存狀態。
- 新增 12 項前端回歸測試及 2 項 Rust 測試；舊碼已重現 PHP 停止失敗留下新設定，以及編輯內容被覆蓋的問題。完整 `pnpm test` 通過 Desktop 161、Release 規則 21、Rust workspace 313、macOS Helper 10 項，另有 7 項既有外部環境測試維持 ignored；`pnpm lint` 通過。最後的復原清理順序調整另通過 services 75 項測試、format、Clippy 與 Agent 建置。
- macOS 使用 SHA-256 驗證通過的既有 PHP 8.2.33、Nginx 1.30.4 與 dnsmasq 2.93 Archive，在獨立暫存資料及非特權埠完成 Start → HTTP/PHP → 儲存重啟 → 停止清理故障注入與設定回復 → 移除故障後重新啟動 → HTTP/PHP → Stop。確認 256M 更新為 384M，故障時嘗試寫入的 512M 未保留，重新啟動仍回應 384M；停止後無殘留程序、Port、PID 或 Socket。此為受影響服務的隔離驗證，不代表 Windows 實機驗收。
- 先前 LAN Share 平行測試曾出現 `AddrInUse`，本次 Agent 預設平行模式連續六輪及完整 workspace 測試均通過，尚未重現根因；保留原服務邏輯與平行測試方式，不宣稱已修復該偶發問題。
- 本批沒有變更版本、Agent Protocol、資料契約、Runtime 內容或已確認的清單排版；未打包、執行 Windows CI 或發布。

## 2026-09-29 未發布：macOS PHP-FPM 請求逾時

- Adminer `lysm` 的伺服器端 SQL 匯入在約 121.9 秒被 PHP-FPM 終止；該 Site 的 Nginx `fastcgi_read_timeout` 已為 360 秒，真正的限制是共用 PHP-FPM pool 的 `request_terminate_timeout = 120s`。
- Repository Owner 指定在 PHP 頁面按 PHP 版本設定 PHP-FPM 請求逾時，預設 180 秒、範圍 1～360 秒；Sites 的每站上限維持 360 秒。儲存時只重啟對應版本的 PHP-FPM，並保留既有 `php.ini` 編輯流程。此未發布變更新增 Agent Protocol `41`。
- Windows 使用 PHP-CGI，沒有 PHP-FPM 的 `request_terminate_timeout`；此次功能只在 macOS 提供，Windows PHP 頁面明示差異。Windows 可調整 `php.ini` 的 `max_execution_time` 與每站 Nginx 回應逾時，但它們不是相同的請求硬性上限。Repository Owner 已確認此平台差異；Windows 對應能力的預計版本於下個 Windows 版本規劃時決定，屆時須於 UI、測試及 Release Notes 清楚標示。
- 本次原始碼的完整 `pnpm test`、`pnpm lint`、針對性 Rust 測試與 `git diff --check` 已通過。Repository Owner 於 2026-09-29 回報「test ok」；未提供個別實機測試項目，因此僅記錄其測試結果，不推定已重新打包、發布或完成其他人工驗收。

## 0.1.29 Stable（Windows-first，已補 macOS ARM64）

- 2026-09-28 Repository Owner 要求進版打包，並指定先建立 Windows x64 候選。四個正式版本來源及 `Cargo.lock` 的 13 個 fabDev workspace 套件已同步為 `0.1.29`；Agent Protocol 維持 `40`。候選原始碼包含本輪 F01～F09 缺陷修正、Site 名稱輸入、主題深淺模式與 Glassmorphism 分隔線修正。App 安裝與更新流程、線上 Runtime Package／Catalog 未變更。
- 本機完整 `pnpm test` 通過 Desktop 148、Release 規則 21、Rust workspace 309、macOS Helper 10 項，共 488 項；另有 7 項 Rust 測試依既有設定維持 ignored。`pnpm lint`、`pnpm build` 與 `git diff --check` 通過。候選原始碼 Commit `5d93a98d8566c4426cfa12ef9012b24f0a80cd8a` 已推送。
- 首輪 Windows x64 [Run `36376180787`](https://github.com/JimmyWon1028/fabdev/actions/runs/36376180787) 的舊有 Windows Helper 測試對空字串引號的預期值不正確，導致原生 Rust 測試失敗，尚未產出 NSIS Artifact。只修正該測試預期值的 Commit `04c009602637ed8c6c21d2a336c335c192e4bf56` 已推送；目標平台測試編譯、`cargo fmt --check` 與 `git diff --check` 通過。
- 第二輪 Windows x64 [Run `36376697892`](https://github.com/JimmyWon1028/fabdev/actions/runs/36376697892) 成功：前端與 Release 規則測試、sidecars、bundled Runtimes、Windows PHP FastCGI worker pool、MSVC workspace、原生 Rust 測試、fabDev Connect、Unsigned NSIS 安裝包及兩個 Artifact 上傳均通過。日誌確認安裝包檔名為 `fabDev_0.1.29_x64-setup.exe`。
- [Installer Artifact](https://github.com/JimmyWon1028/fabdev/actions/runs/36376697892/artifacts/10950989015) `fabDev-Community-Windows-x64` ID `10950989015`，ZIP 49,858,673 bytes、GitHub ZIP SHA-256 `5f6a45454181b33d5a861b2d57e7d5ada8dd2b0e9b50bfe2fb7e8970e5476611`；[Connect Artifact](https://github.com/JimmyWon1028/fabdev/actions/runs/36376697892/artifacts/10950974333) `fabDev-Connect-Windows-x64` ID `10950974333`，ZIP 332,569 bytes、GitHub ZIP SHA-256 `ba822aac06a621d1b993004ae0415712aac3be7171f676ae63b77082c9966647`。兩個 Artifact 保留至 2026-12-27 12:12:11（Asia/Taipei，UTC+8）。Windows 實機 Gate 尚待 Repository Owner 驗收；尚未建立 Tag、Draft 或 Release，也未處理 macOS App 或線上 Runtime Package／Catalog。
- 2026-09-28 Repository Owner 明確回報上述 `0.1.29` Windows x64 候選實機 Gate 通過，並要求發布 Release；本紀錄不推定未提供的個別實機測試細節。依固定流程從 Gate 紀錄 Commit 建立 annotated `v0.1.29` Tag，重新打包 Windows x64 並建立、驗證 Windows-first Draft，通過後 Publish。本次不打包 macOS App，也不處理線上 Runtime Package／Catalog。
- Gate 紀錄 Commit `6b1ad20cd37949beb625e316c2fc30016358e8b3` 已推送，annotated `v0.1.29` Tag Object `1acf63a4b21a1bae9c0c0c22fb081a28f42da98c` 固定指向該 Commit。Windows-first Draft [Run `36377847967`](https://github.com/JimmyWon1028/fabdev/actions/runs/36377847967) 成功：請求驗證、Windows x64 原生測試、Connect、unsigned NSIS 與 Draft Jobs 均通過，macOS Job 依指定 skipped；Manifest `publishedAt=2026-09-28T04:28:03Z`。7 個 Draft App-only Assets 共 50,617,787 bytes，均已重新下載並通過 GitHub 大小／digest、總表、兩份個別 checksum、App／Stable Manifest 逐位元一致性及單一 Windows x64 Installer／Protocol `40` 契約驗證。NSIS 含 214 個檔案，Desktop／Agent／Helper／Connect 與內建 PHP CGI 均為 Windows x64；沒有 macOS 或線上 Runtime Package／Catalog。
- Repository Owner 明確要求 Publish 後，Release ID `397957496` 於 2026-09-28 12:48:09（Asia/Taipei，UTC+8）發布為 `draft=false`、`prerelease=false` 的 Latest Stable。Windows Setup 為 49,865,851 bytes、SHA-256 `ee2ccfda6cddda3f2cbe490e81b2855fcb274de65eddbcd53c84d1ca12549f12`；Connect 為 749,568 bytes、SHA-256 `c8554dcb5253d28b55a72d5f76df1f903e0c30b1d9853f18bccc73d5645fd99e`；App／Stable Manifest 逐位元相同，SHA-256 `596cbe1c5692c4e1322c002364cfe32b7a243df8d7248bbafb5eb105b4c8bdc9`。7 個公開 Assets 已從未登入 Latest URL 全數重新下載並與 Draft 逐位元相同，Asset ID／大小／GitHub digest 未變，個別與總 SHA-256 通過；Release 頁 HTTP 200、Setup Range HTTP 206，Tag 與 Release ID 未移動。沒有殘留 Draft。Latest Manifest 只列 Windows x64 Installer；在 macOS 同版補齊前，macOS App 檢查更新可能回報錯誤，`v0.1.28` macOS DMG 仍可下載。本次未處理 macOS App 或線上 Runtime Package／Catalog。
- 2026-09-28 Repository Owner 明確要求「重新打包並補入 v0.1.29 Release」。從既有 Annotated Tag Commit `6b1ad20cd37949beb625e316c2fc30016358e8b3` 建立隔離 detached worktree，未修改程式碼、版本或 Tag。Bundled Runtime manifest、descriptor 模板、建置與封裝腳本相較已驗證的 `v0.1.28` macOS Stable 未變；dnsmasq 2.93、Nginx 1.30.4、PHP 7.4.33 與 8.2.33 的 Archive／descriptor SHA-256 均與該版公開 DMG 內容相符，因此重用，未重新編譯 Runtime。固定 Tag 的完整 `pnpm test`、`pnpm lint`、`git diff --check` 通過；新 DMG 為 100,334,686 bytes、SHA-256 `e430f4ed322b8500c59f868401444b1a280768a0929720e57887fc212e2aa2e7`。`hdiutil verify`、28 項內部 checksum、App／CLI `0.1.29`、App／CLI／Helper ad-hoc codesign、Desktop／Agent／CLI／Helper ARM64 與四份 bundled Runtime 一致性均通過。
- 同版補版只新增 macOS DMG 與個別 checksum，並替換 `SHA256SUMS`、App／Stable Manifest 與 Release Notes。Windows Setup、Connect 及其個別 checksum 的 Asset ID／大小／digest 未變；Release ID `397957496`、Tag Object `1acf63a4b21a1bae9c0c0c22fb081a28f42da98c`、Commit、`published_at=2026-09-28T04:48:09Z` 與 Manifest `publishedAt=2026-09-28T04:28:03Z` 均保持不變。最終 9 個 App-only Assets 共 150,953,591 bytes，已從未登入公開 Latest URL 全數重新下載並與本機驗證集合逐位元一致；GitHub size／digest、總表、三份個別 checksum 均通過。App／Stable Manifest 逐位元相同，SHA-256 `701e602530975ab1fa2d340f614cf7fa50d9183114b23154cea4c5e2dbec07c8`，同時且只列 Windows x64 與 macOS ARM64 Installer。公開 Release 頁 HTTP 200、macOS DMG Range HTTP 206；安裝、啟動、更新與移除人工驗收依既有程序結果沿用，由 Repository Owner 執行。本次未處理線上 Runtime Package／Catalog。

## 0.1.28 Stable（Windows-first，已補 macOS ARM64）

- 2026-09-25 Repository Owner 要求開始進版並依固定協議先打包 Windows x64。四個正式版本來源及 `Cargo.lock` 的 13 個 fabDev workspace 套件已同步為 `0.1.28`，Agent Protocol 維持 `40`；目前公開 Latest 仍為 `v0.1.27`，尚未建立 `v0.1.28` Tag、Draft 或 Stable Release。
- 候選基礎為已推送到 `main` 的主題與版面改動 Commit `70bb9ca`、`9e940d6`，包含 10 款主題與即時鍵盤切換；既有 Windows 與 macOS 共用的主題偏好契約維持一致。本輪不打包 macOS App，也不處理線上 Runtime Package／Catalog。
- 本機版本更新後完整 `pnpm test` 通過 Desktop 113、Release 規則 20、macOS Helper 10 項及 Rust workspace 測試；`pnpm lint`、`pnpm build` 與 `git diff --check` 通過。候選 Commit `a435a1d60a583697d5de82ce66c7b508b662306c` 已推送；Windows x64 [Run `36111295612`](https://github.com/JimmyWon1028/fabdev/actions/runs/36111295612) 於 2026-09-25 16:08:21～16:14:52（Asia/Taipei，UTC+8）完成，格式、前端測試、Release 契約、Desktop sidecars、Bundled Windows Runtimes、PHP FastCGI worker pool、MSVC workspace、fabDev Connect、Unsigned NSIS 與兩個 Artifact 上傳全數成功；Check Run annotations 為 0。CI 成功不等於 Windows 實機啟動驗收，當時停在 Repository Owner 實機 Gate。
- [Installer Artifact](https://github.com/JimmyWon1028/fabdev/actions/runs/36111295612/artifacts/10852908896) `fabDev-Community-Windows-x64` ID `10852908896`，ZIP 49,846,223 bytes、GitHub ZIP SHA-256 `8b6a3cc42eb011c30565fdbc2da75dfdb903588897822d789615b0eb3b7f59e1`，建置日誌確認內含 `fabDev_0.1.28_x64-setup.exe`；[Connect Artifact](https://github.com/JimmyWon1028/fabdev/actions/runs/36111295612/artifacts/10853013729) `fabDev-Connect-Windows-x64` ID `10853013729`，ZIP 332,578 bytes、GitHub ZIP SHA-256 `f50720c32c6aa0a3bf3bcf41d82e26d9e88761692268d256563ce69a21ceca29`。兩個 Artifact 保留至 2026-12-24 16:08:21（Asia/Taipei，UTC+8）。本輪未在 macOS 下載安裝包重做實機驗收，也未建立 Tag、Draft、Release 或處理線上 Runtime。
- 2026-09-25 Repository Owner 明確回報上述 Windows 候選實機 Gate 通過，並要求發布 Release；本紀錄不推定未提供的個別實機測試細節。接續依固定協議建立 Gate 紀錄 Commit 與 annotated `v0.1.28` Tag，從固定 Tag 重新打包 Windows x64、建立並驗證 Windows-first Draft 後 Publish；不打包 macOS，也不處理線上 Runtime Package／Catalog。
- Gate 紀錄 Commit `f3645d5d20cfceca53f6dba6ae5849afcf4cd321` 已推送，Annotated Tag `v0.1.28` 的 Tag Object 為 `ea5094153412913c66478ed393c2e9dcb42627d2`，固定指向該 Commit。Windows-first Draft [Run `36112452167`](https://github.com/JimmyWon1028/fabdev/actions/runs/36112452167) 成功，Windows x64 建置與 Draft Jobs 通過，macOS Job 依指定 skipped。Draft 7 個 App-only Assets 的 GitHub 大小／digest、總表與兩份個別 checksum、App／Stable Manifest 逐位元一致性、`0.1.28`／Protocol `40`／單一 Windows x64 Installer、214 項 NSIS 內容，以及 Desktop／Agent／Helper／Connect／PHP CGI x64 架構均通過；沒有選裝 Runtime Package／Catalog。
- Repository Owner 明確核准 Publish 後，Release ID `396444623` 於 2026-09-25 16:49:46（Asia/Taipei，UTC+8）發布為 Latest Stable，狀態為 `draft=false`、`prerelease=false`。7 個 App-only Assets 共 50,606,340 bytes；Windows Setup 為 49,854,404 bytes、SHA-256 `fe274ed4112629642d0147c1868a3125b5996d8ed3b56fab6269533cec9eabf2`，Connect 為 749,568 bytes、SHA-256 `962f9a69ef5ef527b33865d7e78d2193c1383e7cc24bed4726dfee62c07b62c0`，App／Stable Manifest 逐位元相同，SHA-256 `a3422a3fecf3f1a63856f8d963a3a6ade7ba0cc3c380b9bbed3498c8bf01d4a8`，`publishedAt=2026-09-25T08:21:06Z`。全部 7 個資產已從未登入公開 URL 重新下載，與 Draft 逐位元相同，Asset ID／大小／digest 未變；公開 Latest Release 頁與 Stable Manifest 均可匿名取得。沒有殘留 Draft Release。Windows-first 發布當時的 Latest Manifest 只列 Windows x64 Installer；在同版 macOS ARM64 DMG 補齊前，macOS App 檢查更新可能回報錯誤，先前 `v0.1.27` macOS DMG 保留可下載。本次未處理線上 Runtime Package／Catalog。
- 2026-09-25 Repository Owner 要求同版補齊 macOS ARM64，並明確授權「重新打包 v0.1.28 macOS ARM64 DMG」。從既有 Annotated Tag Commit `f3645d5d20cfceca53f6dba6ae5849afcf4cd321` 建立隔離 detached worktree，未修改程式碼、版本或 Tag。Bundled Runtime manifest、descriptor、建置及封裝腳本相較上一個已驗證 macOS Stable `v0.1.27` 未變；dnsmasq 2.93、Nginx 1.30.4、PHP 7.4.33 與 PHP 8.2.33 Archive 已與上一版公開 DMG 逐位元比對並重用，未重新建置選裝 Runtime Package／Catalog。完整 `pnpm test` 通過 Desktop 113、Release 規則 20、Rust workspace 與 macOS Helper 10 項；`pnpm lint`、`git diff --check` 通過。DMG 為 100,778,364 bytes、SHA-256 `071591bce033f455cc93ead82a2a6988d92c2428a67714c9297d17c69b2ee3d0`；`hdiutil verify`、28 項內部 checksum、App／CLI `0.1.28`、App／CLI／Helper ad-hoc codesign、Desktop／Agent／CLI／Helper 與主要 Runtime Binary ARM64、無 Homebrew 執行期依賴、Runtime Archive 與 descriptor 一致性均通過。
- macOS 補版只新增 DMG 與個別 checksum，並替換 `SHA256SUMS`、App／Stable Manifest 與 Release Notes。Windows Setup、Connect 與其個別 checksum 的 Asset ID、大小與 digest 皆未改變；Release ID、Tag Object `ea5094153412913c66478ed393c2e9dcb42627d2`、Commit、`published_at=2026-09-25T08:49:46Z` 與 Manifest `publishedAt=2026-09-25T08:21:06Z` 均保持不變。最終 9 個 App-only Assets 共 151,385,822 bytes，已從未登入公開 URL 全數重新下載，與本機已驗證集合逐位元一致，GitHub size／digest、總表與三份個別 checksum 均通過。App／Stable Manifest 逐位元相同，SHA-256 `46e2ccb9412911def7d43b1c05688c796a63f199a874e4ba2fd6a1b20448d506`，同時且只列 Windows x64 與 macOS ARM64 Installer；安裝、啟動、更新與移除人工驗收依既有程序結果沿用，由 Repository Owner 執行。

## 0.1.27 Stable（Windows-first，已補 macOS ARM64）

- 2026-09-24 Repository Owner 明確要求開始下一版進版打包，依固定 Windows-first Gate 先建立 Windows x64 候選。四個正式版本來源及 `Cargo.lock` 的 13 個 fabDev workspace 套件已同步為 `0.1.27`，Agent Protocol 維持 `40`。
- 本次候選包含 `v0.1.26` 之後已提交的 macOS Helper UDP DNS flow 修復、可選主題、Proxy upstream 網路失敗後 client 復原、Desktop 啟動／結束提示、Cyberpunk 主題與 dnsmasq `.test` 設定修正。`note.txt` 與 `res/` 是本機參考檔，已由 `.gitignore` 排除。
- 本機 `pnpm test`、`pnpm lint`、`pnpm run build:web` 與 `git diff --check` 均通過。候選 Commit `a66829a81ec46065a0690f898e1de26824bfe4d7` 已推送；Windows x64 [Run `35950396947`](https://github.com/JimmyWon1028/fabdev/actions/runs/35950396947) 於 2026-09-24 11:11:19～11:18:02（Asia/Taipei，UTC+8）完成，格式、前端測試、Release 契約、Desktop sidecars、Bundled Windows Runtimes、PHP FastCGI worker pool、MSVC workspace、fabDev Connect、Unsigned NSIS 與兩個 Artifact 上傳全數成功，Check Run annotations 為 0。
- [Installer Artifact](https://github.com/JimmyWon1028/fabdev/actions/runs/35950396947/artifacts/10788811941) `fabDev-Community-Windows-x64` ID `10788811941`，ZIP 49,552,085 bytes、GitHub ZIP SHA-256 `e1c90a6043ae89c090b58df24d6bf2e7bd78cb1c461ed8929d818ff16ff1a479`，建置日誌確認內含 `fabDev_0.1.27_x64-setup.exe`；[Connect Artifact](https://github.com/JimmyWon1028/fabdev/actions/runs/35950396947/artifacts/10788428575) `fabDev-Connect-Windows-x64` ID `10788428575`，ZIP 332,556 bytes、GitHub ZIP SHA-256 `da9e7fafe4ff42c5bfccbbfeaf0a63ff4f7bb2efec6d300c423ef4f3d3b67708`。兩個 Artifact 保留至 2026-12-23 11:11:19（Asia/Taipei，UTC+8）；CI 成功不等於 Windows 實機啟動驗收。
- 以 `/tmp` 隔離資料與非特權埠驗證 `0.1.27` Agent／CLI：Protocol `40` Ping、Start、`demo.test` DNS 回覆 `127.0.0.1`、PHP HTTP 回覆與 Stop 均成功；DNS 55335、HTTP 18085、HTTPS 18445 在 Stop 後均可重新綁定。
- 2026-09-24 Repository Owner 明確確認此 Windows x64 候選的實機 Gate 通過，並已要求發布 Release；本紀錄不推定未提供的個別實機測試細節。接續固定 `v0.1.27` Annotated Tag，從該 Tag 重打包 Windows x64 並建立 Draft、驗證資產後發布 Windows-first Stable。此 Gate 時點尚未建立 Tag、Draft 或 Stable Release，也未打包 macOS DMG 或處理線上 Runtime Package／Catalog。
- Gate 紀錄 Commit `3faf3607e68eede8ceef6e811680d0fb4fb1f349` 已推送，Annotated Tag `v0.1.27` 的 Tag Object 為 `6cd0b877ae200e13840c91937c63c04f7f338597`，固定指向該 Commit。Windows-only Draft [Run `35951595656`](https://github.com/JimmyWon1028/fabdev/actions/runs/35951595656) 於 2026-09-24 11:28:35～11:44:04（Asia/Taipei，UTC+8）完成，Windows 建置與 Draft Jobs 成功，macOS Job 依指定 skipped。
- Release ID `395300351` 於 2026-09-24 11:50:50（Asia/Taipei，UTC+8）發布為 Latest Stable；7 個 App-only Assets 共 50,304,839 bytes。Windows Setup 為 49,552,903 bytes、SHA-256 `ea809cd521e614282d02c7d407570f71029ee9c0ca6436e3d3f8f47a3e3c975e`；Connect 為 749,568 bytes、SHA-256 `32b97ddd35b800ec27f120601bd9b436b42ef034b47cb137d7defec0afd3459c`；App／Stable Manifest 逐位元相同，SHA-256 `a59c34db749c7980d1ab6b9345ef577ca08127958543ac581f5d33c97cb9061b`，`publishedAt=2026-09-24T03:28:16Z`，只列 Windows x64 Installer、Protocol `40`。全部資產已在 Draft 與 Publish 後重新下載，公開檔與 Draft 逐位元相同，GitHub Asset ID／大小／digest、個別與總 SHA-256 均未改變；公開 Release 頁與 Latest Manifest 可匿名取得。沒有殘留 Draft Release。此版尚無 macOS ARM64 DMG，也未處理線上 Runtime Package／Catalog。
- 2026-09-24 Repository Owner 要求補齊同版 macOS ARM64 並打包。使用隔離 detached worktree 從 Annotated Tag Commit `3faf3607e68eede8ceef6e811680d0fb4fb1f349` 建置，未修改程式碼、版本或 Tag。Bundled Runtime manifest、descriptor 與封裝腳本相較前一個已驗證 macOS Stable `v0.1.26` 未變；dnsmasq 2.93、Nginx 1.30.4、PHP 7.4.33 與 PHP 8.2.33 Archive 已與公開 `v0.1.26` DMG 逐位元比對並重用。完整 `pnpm test` 與 `pnpm lint` 通過，macOS Helper 10 項及 Release 規則 20 項測試通過；`git diff --check` 通過。DMG 為 100,064,230 bytes、SHA-256 `637b3b42d830747e05cca8a045b16e34311325b5f1ba86e360cbc582ba6bcf68`；`hdiutil verify`、28 項內部 checksum、App／CLI `0.1.27`、App／CLI／Helper ad-hoc codesign、Desktop／Agent／CLI／Helper 與主要 Runtime Binary ARM64、Runtime Archive 一致性及無 Homebrew 執行期依賴均通過。
- macOS 補版只新增 DMG 與個別 checksum，並替換 `SHA256SUMS`、App／Stable Manifest 與 Release Notes。Windows Setup、Connect 與其個別 checksum 的 Asset ID、大小及 digest 皆未改變；Release ID、Tag Object `6cd0b877ae200e13840c91937c63c04f7f338597`、Commit、`published_at=2026-09-24T03:50:50Z` 與 Manifest `publishedAt=2026-09-24T03:28:16Z` 均保持不變。最終 9 個 App-only Assets 共 150,370,187 bytes，已從未登入公開 URL 全數重新下載，與發布前集合逐位元一致，GitHub size／digest、總表與三份個別 checksum 均通過。跨平台 App／Stable Manifest 逐位元相同，SHA-256 `50075f4383673165924d94203124bb030f21fd97e0ffee31bde39c58961a5f23`，只列 Windows x64 與 macOS ARM64 Installer，未包含線上 Runtime Package／Catalog。安裝、更新與移除人工驗收依既有程序結果沿用，由 Repository Owner 執行。

## 2026-09-24 macOS Helper UDP DNS 修復與驗證

- `megatower.test` 間歇無法解析時，直接查詢 dnsmasq `127.0.0.1:53535` 正常，但經 System Helper `127.0.0.1:53` 的同一 UDP socket 連續五筆查詢只有第 1、3、5 筆收到回覆。原因是 Helper 只對每個 client flow 呼叫一次 `receiveMessage()`，回覆後即取消整個 flow。
- macOS Helper 現在持續接收同一 client flow 的 datagram，每筆 DNS request 獨立轉送到固定的 `127.0.0.1:53535`；只在該筆回覆或三秒逾時後清理 backend exchange，並在 client 取消、失敗、Helper 停止或閒置 30 秒後清理 session。新增連續查詢、backend timeout 後恢復與 client 閒置清理回歸測試。
- `pnpm run test:helper:macos` 10/10、`pnpm run lint:helper:macos`、`pnpm run build:helper:macos`、完整 `pnpm test`／`pnpm lint` 與 `git diff --check` 通過。取得管理員授權後已替換本機 `local-test` Helper；安裝檔 SHA-256 與新建置 binary 相同，LaunchDaemon 持續運行。
- 實際 `127.0.0.1:53` 同一 UDP socket 連續查詢 10/10、快速連送 20/20 且 transaction ID 無遺漏；另持續觀察滿 600 秒，DNS 查詢 120/120、`http://megatower.test/` HTTP 200 為 120/120。觀察結束後 DNS 53、HTTP 80、HTTPS 443 入口仍可連線，網站仍回 HTTP 200。
- Windows `.test` 網域由 Windows Helper 維護受管理的 `hosts` 區塊，不使用 macOS UDP `53→53535` 轉送；本次未改 Windows 程式碼，也未做 Windows 實機重測。`megatower.test`／`demo.test` HTTPS 的 SNI 錯誤在直接連後端 8443 時同樣發生，故本次不宣稱 HTTPS 網站驗收通過。未進版、重新打包 DMG、建立 Tag 或發布 Release。

## 0.1.26 Stable（Windows-first，已補 macOS ARM64）

- 背景啟動新增「啟動時顯示主控面板」設定且預設關閉，服務仍依使用者偏好自動恢復；背景 Quit 不再先顯示主視窗或 Dock 圖示，只有關閉失敗才恢復視窗與錯誤。
- 一般頁面左右留白縮減為原本一半，Sites／Proxy 名稱欄取得更多可用寬度；Site 新增／編輯欄位關閉首字母自動大寫，既有清單排版契約維持不變。
- Dashboard 服務狀態、macOS Nginx master 辨識及 Windows bundled PHP receipt 補寫已強化；Proxy 上游完整支援 HTTP／HTTPS，WSI 使用 HTTPS upstream 並維持既有 Port、Origins 與 120 秒 timeout。
- Windows x64 Release ID `392254189` 於 2026-09-20 09:02:07（Asia/Taipei，UTC+8）發布為 Latest Stable。初次 7 個 Windows-first App-only Assets 共 50,294,751 bytes，公開重新下載後與 Draft 逐位元一致；Setup SHA-256 為 `3d15ddbd9475cdd30758f01de33b54e02d212aa0888110a834dbf2acb59f5303`，Connect 為 `fed39c5930c32ed6ca48b4e9a6308553952ad43eb86648b4d119d578d1fff8dd`。
- macOS ARM64 已依 Repository Owner 明確重新打包與補齊授權，使用固定 Tag Commit `76d6c2d50561d29fcc95e00e27c17187731b757a` 建立同版 Community DMG；未移動 Tag、重建或覆蓋 Windows Binary。DMG 為 100,053,655 bytes，SHA-256 `16218fb8309b35767714222332314f57e8d3934b9933438e287ef8a8b9572ef2`；最終 9 個 App-only Assets 共 150,349,524 bytes，跨平台 App／Stable Manifest SHA-256 為 `a044ee976c0ea43256da0615eebca3668c653ee823844f1657d56bf63f3f9922`。

## 0.1.25 Stable（Windows-first，已補 macOS ARM64）

- Sites 與 Proxy 的新增／編輯彈窗修正 macOS 拖曳選取文字時誤觸背景關閉的問題。共用 `AppModal` 只在 Pointer 按下與放開都位於背景遮罩時關閉，並加入正常背景關閉、從彈窗內開始拖曳及手勢取消的回歸測試。
- Sites 名稱與 Proxy ID 在清單中固定維持單行，欄寬不足時顯示省略號，並保留滑鼠停留查看完整值，不改動既有清單欄位配置。
- 已檢查目前全部編輯彈窗（Sites、Proxy）；表單有未儲存修改時，背景、關閉按鈕、取消按鈕與 Escape 關閉前都會先確認，保存進行中維持不可關閉。
- Sites 清單加入唯讀的一鍵診斷，檢查 Site 狀態、專案資料夾、Document Root、DNS／53、Nginx、HTTP／80、HTTPS 憑證檔與 443 listener、PHP／FastCGI 及 MariaDB，並顯示最多 20 筆近期相關受管 Log。複製報告會遮罩專案路徑、fabDev 資料路徑、使用者 Home、URL credentials 與含 Token／密碼等敏感欄位；新增的 Agent request／response 使開發來源 Protocol 升為 `40`。
- 2026-09-12 macOS dev smoke：實際 Agent `ping` 回報 Protocol `40`；`adminer.test` 的 HTTP 200 與 `fabtech.test` 的 HTTP 301／HTTPS 443 分支各自 9 項檢查全數通過，近期 access／error Log 正常回傳且 Home 路徑已遮罩。Vite 實際互動已驗證 Sites 與 Proxy 從輸入框拖曳選取文字並放開於遮罩外時彈窗維持開啟，無修改時點擊背景仍正常關閉；原生 Tauri 放棄修改確認仍保留為 App 視窗人工驗收項目。
- PHP 服務設定加入既有 `php.ini` 的受管路徑遷移：只重定位 fabDev Runtime、extension API、Service Log 與 Session 的絕對路徑，保留記憶體、時區及外部 Extension 等使用者自訂值。這會修復舊版共用預設曾把 PHP 7.4 指向 PHP 8.2 Runtime／Log 的資料，也涵蓋 PHP 8.2、8.4、8.5 同系列 Runtime patch 更新；共新增四項回歸測試。macOS dev 已實際把既有 PHP 7.4 設定安全遷回 7.4.33，OPcache、Imagick、IMAP 均成功載入，PHP 7.4 的 `tei.test`／`api.tei.test` 與 PHP 8.2 的 `adminer.test` 回應 HTTP 200，`fabtech.test` 的 HTTPS 入口回應 HTTP 301。完整 `pnpm test` 通過 Desktop 97、Release 規則 19、Rust 296 與 macOS Helper 9 項測試，另有 7 項外部環境測試維持 ignored；`pnpm lint` 與 `git diff --check` 通過。
- 2026-09-12 macOS 選裝 Runtime 實測：dev Agent 從正式 `fabdev-runtimes` Catalog sequence 4 下載並驗證 PHP 8.4.24（51,508,954 bytes，SHA-256 `d2061309da8f76e0b70ca11897cd0fd39249096c5ddba352789a4b2bde747949`），並重新驗證既有快取後安裝 PHP 8.5.10（52,772,681 bytes，SHA-256 `becf06f1d74d63464c31bb05c5b2f3fadc2ce27fd4363dc4cbf92a4068d327e9`）；兩版安裝健康檢查、CLI 的 OPcache／Imagick／IMAP、各自 4 個 PHP-FPM process 與暫時 Site HTTP 200 均通過，回應版本分別為 8.4.24、8.5.10。暫時 Site 已移除，原有 PHP 7.4／8.2 Site 仍為 HTTP 200，全域 PHP 保持 8.2.33；PHP 8.4／8.5 Runtime 保留為已安裝。
- PHP 版本切換、Site 移除與批次套用 Site 設定在 Nginx graceful reload 後，會等待 reload 前的 worker 退出才停止已無 Site 使用的舊 PHP-FPM；若無法確認安全退場，舊 pool 會保留到 Web services 停止，避免舊 worker 連線到已移除的 Socket 而短暫回 502。新增 Nginx worker 辨識與排空 Gate 回歸測試；macOS dev 實際由 PHP 8.4.24 切到 8.5.10 時，切換窗口連續 240 次請求全數 HTTP 200，8.5 接管後舊 8.4 pool 正常停止，臨時 Site 移除後 8.4／8.5 測試 pool 亦已清理，原有 PHP 7.4／8.2 Site 仍為 HTTP 200。
- `fabdev-mcp` 第一階段保留為後續項目，未納入 `0.1.25`，目前 `0.1.27` 亦尚未實作。未來從既有 Agent Protocol 建立唯讀薄型轉接層，先提供 Sites 清單、Site 資訊、服務狀態、單一 Site 診斷及已遮罩的近期 Log；目前不開始實作，也不開放任意 Shell、檔案讀取或任何變更操作。
- 2026-09-13 Repository Owner 明確要求開始 `0.1.25` 進版打包程序並依協議先做 Windows x64。根目錄／Desktop `package.json`、Tauri 設定、Cargo workspace 與 `Cargo.lock` 內 13 個 fabDev 套件已同步為 `0.1.25`，Agent Protocol 為 `40`。本機完整 `pnpm test` 通過 Desktop 97、Release 規則 19、Rust 296 與 macOS Helper 9 項測試，另有 7 項外部環境測試維持 ignored；Cargo workspace check、`pnpm lint` 與 `git diff --check` 通過。候選 Commit `563e551ff98d82ae1a935be5c9c7fb8883c18dc6` 已推送；Windows x64 Run [`34704072483`](https://github.com/JimmyWon1028/fabdev/actions/runs/34704072483) 於 2026-09-13 00:03:31～00:09:56（Asia/Taipei，UTC+8）完成，格式、前端測試、Release 契約、Bundled Windows Runtimes、PHP FastCGI worker pool、MSVC workspace、fabDev Connect、Unsigned NSIS 與兩個 Artifact 上傳全數成功，Check Run annotations 為 0。Artifact `fabDev-Community-Windows-x64` ID `10300539683`、ZIP 49,503,640 bytes；`fabDev-Connect-Windows-x64` ID `10301148101`、ZIP 332,543 bytes，保留至 2026-12-12 00:03:28（Asia/Taipei，UTC+8）。Repository Owner 已明確回報此候選的 Windows `0.1.25` 實機 Gate 通過，並授權提交及推送 Gate 結果、建立 annotated Tag `v0.1.25`、重新打包 Windows x64 及建立 Windows-first Draft；不包含 Publish Stable、macOS 或線上 Runtime Package 授權。
- 2026-09-13 Windows-first Draft Gate 已完成。Gate 紀錄 Commit `3191e67973483060ed401afa03107bce987ca09c` 已推送；Annotated Tag `v0.1.25` 的 Tag Object 為 `24f009bccebc7ffd07a1b2e19cf753e2c8276cf9`，固定指向該 Commit。Draft workflow [Run `34704822912`](https://github.com/JimmyWon1028/fabdev/actions/runs/34704822912) 於 2026-09-13 00:18:27～00:35:02（Asia/Taipei，UTC+8）完成，Request、Windows x64 重打包與 Draft Jobs 全數成功，macOS Job 依指定 skipped。Release ID `387633199` 維持 `draft=true`、`prerelease=false`、`published_at=null`，固定 Manifest `publishedAt=2026-09-12T16:18:12Z`；共 7 個 App-only Assets、50,253,092 bytes，未含 macOS、線上 Runtime Package 或 Catalog。Windows Setup 為 49,501,156 bytes、SHA-256 `7e5ef4a14e52db149f565cfaab0dd75384b2c9f696deba7c627502c1bec88237`；Connect 為 749,568 bytes、SHA-256 `287b6ae306b410bd15c4655cb2e414b4591cd556522c2f0bd4ee8d3dfca598cf`；App／Stable Manifest SHA-256 均為 `30398d136ae1d2e6c5c04792e5a36bd10f337d11d4d9144a3bb36d83920bd989`。workflow 已在上傳前驗證 `SHA256SUMS`、兩份個別 checksum、Manifest 平台邊界及無 Runtime Asset；Draft 上傳後的全 Asset 重新下載比對、Release Notes、公開邊界與 Publish 仍待後續明確 Gate，不得將目前 Draft 描述為 Stable。
- 2026-09-13 Repository Owner 明確要求完成 Release，授權完成資產驗證、Release Notes 與 Publish。7 個 Draft Assets 已全部重新下載並逐檔通過 GitHub size／digest、`SHA256SUMS`、兩份個別 checksum 及 Draft 檔逐位元比對；App／Stable Manifest 逐位元一致，為 App `0.1.25`、Agent Protocol `40`、`requiresFullInstaller=true`，且只列單一 Windows x64 Installer。NSIS 可解出 214 個檔案，Desktop／Agent／Helper／Connect 與 PHP 主要執行檔為 Windows x64，內建 PHP 7.4.33／8.2.33 均包含 IMAP、OPcache、MySQLi 與 PDO MySQL；沒有 macOS、線上 Runtime Catalog、Package 或 Archive。Release ID `387633199` 已於 2026-09-13 00:44:59（Asia/Taipei，UTC+8）發布為 `draft=false`、`prerelease=false` 的 Latest Stable。Publish 後全部 7 個 Assets 已由未登入公開 URL 再次下載，Asset ID、大小、GitHub digest 與 Draft 驗收檔逐位元一致；公開 Release 頁回傳 HTTP 200，Setup Range 回傳 HTTP 206，Latest Stable Manifest 與版本 Manifest 一致。Setup SHA-256 維持 `7e5ef4a14e52db149f565cfaab0dd75384b2c9f696deba7c627502c1bec88237`，Connect 維持 `287b6ae306b410bd15c4655cb2e414b4591cd556522c2f0bd4ee8d3dfca598cf`，Manifest 維持 `30398d136ae1d2e6c5c04792e5a36bd10f337d11d4d9144a3bb36d83920bd989`；遠端 Tag Object 與 peeled Commit 未移動，目前沒有殘留 Draft Release。
- 2026-09-13 Repository Owner 明確要求補齊 macOS 並授權「重新打包」。建置使用隔離 detached worktree 與既有 Annotated Tag Commit `3191e67973483060ed401afa03107bce987ca09c`，未修改程式碼、共用設定或 Tag；bundled Runtime manifest、descriptor 與封裝腳本相較前一個已驗證 macOS Stable 均未變，因此重用並逐位元驗證 dnsmasq 2.93、Nginx 1.30.4、PHP 7.4.33 與 PHP 8.2.33 Archive。DMG 為 100,053,217 bytes，SHA-256 `118a89b6435eb05cf788fc7d8c58dd82ba1661c6ffc54828449e26aa1578fe51`；`hdiutil verify`、外部及內部 checksum、App／CLI 0.1.25、ad-hoc codesign、Desktop／Agent／CLI／Helper ARM64、Runtime descriptor 與無 Homebrew 執行期依賴均通過。補版只新增 macOS DMG 與其 checksum，替換跨平台 `SHA256SUMS`、App／Stable Manifest 與 Release Notes；Windows Setup、Connect 及其個別 checksum 的 Asset ID、大小與 digest 均未改變，Release ID、Tag 與發布時間亦保持不變。最終 9 個 App-only Assets、共 150,307,427 bytes，已由未登入公開 URL 全部下載並與發布集合逐位元一致；GitHub size／digest、總表、三份個別 checksum、兩份逐位元一致 Manifest、Latest Manifest、Release HTTP 200 及兩平台 Installer Range HTTP 206 均通過，未包含線上 Runtime Catalog、Package 或 Archive。

## 已完成

- Tauri／Vue Desktop、Rust Agent／CLI、macOS Unix Socket／Windows Named Pipe Protocol 40 與 SQLite Site Registry。
- `v0.1.21` 起 App Release 固定為 App-only；`fabdev` 只放 Installer、fabDev Connect、App Manifest 與 checksum，線上 Runtime Catalog／Package 改由獨立公開儲存庫 `fabdev-runtimes` 管理。
- Runtime Catalog schema v2 以單調遞增 sequence 管理安裝列表；`catalog-v1` 保存 11 個既有 Package，`catalog-v2` 驗證可只移除 Node.js 20.20.2，`catalog-v3` 重用原 URL／大小／SHA-256 恢復，`catalog-v4` 保留原 11 項並新增 macOS PHP 8.5.10。
- macOS App 與 `pnpm dev` 內建 dnsmasq 2.93、Nginx 1.30.4、PHP 7.4.33、PHP 8.2.33；首次啟動只補缺少版本，保留既有開發資料。
- macOS 與 Windows 在 Site Registry 完全空白時建立唯一的 `demo.test`；Community 首次初始化會把 Site Home 固定在範例專案的父目錄，避免掃描其他本機專案，已有任何 Site 時不新增或覆蓋。
- `.test` DNS、Nginx、53／80／443 固定 Helper，以及 Start All／Stop All 與 menu bar 狀態。
- 每 Site HTTPS 啟用／停用、本機 CA 與 SAN 憑證、macOS Login Keychain／Windows Current User Root 信任，以及 HTTP 自動轉址 HTTPS。
- 多 Site、新增／移除、document root 偵測、每 Site PHP 7.4／8.2／8.4 切換，以及不使用 PHP 的純靜態 Site；每個 Site 可設定 1～360 秒的上游回應逾時，預設 120 秒並寫入 Nginx `fastcgi_read_timeout`。
- Site Home 預設為 `~/Sites`；第一層非隱藏資料夾自動成為同名 `.test` Site，並保留原有 linked site。
- Sites 與 Proxy 主控台支援版本化 JSON 匯出／匯入；Sites 依網域略過重複，Proxy 依 ID、網域或 Listener Port 略過重複。
- PHP 7.4.33、8.2.33、8.4.24 並行服務、全域 PHP、Runtime 安裝／移除與持久 `php.ini`；上傳限制為 64M。Windows PHP-CGI 依 PHP 系列保存 2／4／8 個 FastCGI Worker，預設 4，套用時只重啟對應 pool；macOS 維持既有 PHP-FPM 管理方式。
- 0.1.19 PHP 設定畫面移除共用的「預設 php.ini」項目；各版本的「ERP 參數」改為依 macOS／Windows 平台及 PHP 7.4／8.2／8.4 載入對應內建預設，新安裝 Runtime 的空白 `php.ini` 也會自動初始化為該版本預設。目前所有版本與 fallback 的 ERP 預設 `memory_limit` 統一為 `256M`。Windows 同時依版本啟用 GD：PHP 7.4 使用 `gd2`，PHP 8.x 使用 `gd`；既有非空白自訂 `php.ini` 不會被覆蓋。
- PHP 7.4 與 8.2 內建 Runtime 可安全移除；仍保留全域版本與 Site 使用中保護，明確移除後不會在下次啟動自動補回。
- 左側倒數第二項 Node.js 頁面提供 macOS ARM64／Windows x64 Node.js 20.20.2／24.20.0 並存選裝；預設均未安裝，支援每個版本安裝／更新／移除、明確設為全域及動態 terminal shim，不使用 nvm，也不接管外部 Node.js。
- 左側 Proxy Manager、Agent／CLI 的新增／移除、全部與單獨啟動／停止；全新安裝的 Proxy 清單為空，使用者設定與啟動狀態保存在 SQLite，所有 Listener 只綁 loopback，Port 衝突與上游故障互相隔離。新連線的上游回應逾時預設為 120 秒、上限 360 秒，既有明確保存值保持不變。
- 設定頁可持久開關「App 開啟時自動啟動服務」；預設開啟，已運行不重啟，部分異常會先清理再啟動。
- Community DMG 讓 App 內建 DNS、Nginx、PHP 7.4／8.2，並含 Helper、安裝／移除程序與唯一 `demo.test`；PHP 8.4、MariaDB 維持獨立選裝套件。
- 總覽的 Web 服務控制使用單一狀態按鈕：全部運行時顯示「全部停止」，其他狀態顯示「全部啟動」。
- 總覽的 MariaDB 卡片只顯示連線與運行狀態；啟動、停止及設定操作統一放在 MariaDB 頁面。
- menu bar、macOS App 選單及 `Command+Q` 的 `Quit fabDev` 會走同一套退出流程，先停止 Web 全部服務與 MariaDB、清理受管孤兒程序，再關閉 Agent 與 Desktop。
- Community Runtime 依平台使用 `*-macos-arm64-community`／`*-windows-x64-community` 命名、`community-ad-hoc` 描述及獨立 Catalog；開發套件維持 `*-dev`。
- Windows Named Pipe Agent、Nginx／PHP-CGI Platform Adapter、白名單 Hosts Helper 與單一使用者 NSIS 安裝程式。
- Windows 首次啟動會安裝內附 Nginx 1.30.4、PHP 7.4.33／8.2.33，並建立唯一的 `demo.test`。
- macOS ARM64／Windows x64 MariaDB 12.3.2 Portable Runtime、主控台／menu bar／CLI 的獨立 Install／Start／Stop／Remove、3306 衝突檢查及隔離資料目錄。
- Sites 畫面的多 Site `LAN Site Share`：多個 Site 共用主機高位 Port 並由 Nginx 依 Host 分流；可逐一停止，最後一個 Site、Stop All、Agent Shutdown 或 App Quit 會釋放 Listener。
- Windows `fabdev-connect.exe`：UAC 後自動管理多個有明確標記的 `.test` hosts，以非同步 Client `127.0.0.1:80` 代理轉送到主機，保存最後使用的主機與 Sites，並在從 Parallels Shared Folders 啟動時自動轉存本機 Runtime，再要求 UAC。

## 最近驗證

- 2026-09-10：Repository Owner 明確授權重新打包並替換 `v0.1.24` 的 macOS ARM64 Asset。建置使用隔離 detached worktree 與 Commit `e3fa037611300f4979a336812633d0663666cc5a`，加入 macOS PHP 8.5.10 線上安裝支援；Annotated Tag 仍固定在 Commit `21bd9787ed5ccb1dd5ff5900df1e1ce2c158b38e`。四個內建 Runtime Archive 與先前 `v0.1.24` DMG 逐位元一致，未重新編譯未變更的 bundled Runtime。Desktop 91、Release 規則 19、Rust 287、macOS Helper 9 項測試通過，另有 7 項需外部 Runtime／PHP／公開網路的 Rust 測試維持 ignored；`pnpm lint`、Cargo workspace check、Helper lint、`git diff --check` 及 Windows x64 Run [`34432390677`](https://github.com/JimmyWon1028/fabdev/actions/runs/34432390677) 通過。新 DMG 為 100,061,256 bytes，SHA-256 `877d9b94e62622118f45f52cf1dffa63120b3521dcaed293f2ab443164ce6150`；`hdiutil verify`、DMG 內外 checksum、App／CLI／Helper ad-hoc codesign 及 ARM64 架構均通過。DMG 內 Release Agent 已從公開 Catalog sequence 4 實際下載、驗證並安裝 PHP 8.5.10，PHP CLI 與主要模組載入正常。Release ID `385364449`、Release 發布時間、Tag Object 與 peeled Commit 均未改變；既有 Windows／Connect Asset ID、大小與 digest 均未改變。九個公開 Assets 共 150,295,248 bytes，已由未登入 URL 全部重新下載並與最終產物逐位元一致；個別與總 checksum、GitHub digest、Latest Manifest、DMG 映像均驗證通過。App／Stable Manifest SHA-256 為 `54a024d8a58290772a7256cd0f144fdfb5016d58d4fde636435b59a94a205a78`，固定 `publishedAt=2026-09-09T08:45:10Z` 且只列 Windows x64 與 macOS ARM64 Installer。
- 2026-09-10：`fabdev-runtimes` Commit `487aebf51a62dfc6330417483a8da09f9babd6f7` 已發布 Latest [`catalog-v4`](https://github.com/JimmyWon1028/fabdev-runtimes/releases/tag/catalog-v4)，Release ID `385979498`，發布時間為 2026-09-10 11:16:03（Asia/Taipei, UTC+8）。Catalog sequence 4 保留原有 11 個項目的 URL、大小與 SHA-256，只新增 macOS ARM64 PHP 8.5.10；Catalog 為 10,054 bytes、SHA-256 `537524b0d22a9facfb94b41f4a35d6ea29b50d54597d8746824b4386a899a226`，PHP Package 為 52,772,681 bytes、SHA-256 `becf06f1d74d63464c31bb05c5b2f3fadc2ce27fd4363dc4cbf92a4068d327e9`。三個公開 Assets 已驗證大小、GitHub digest、`SHA256SUMS` 及未登入下載；開發版與新 DMG 的 Release Agent 均完成 PHP 8.5.10 真實線上安裝。
- 2026-09-09：Repository Owner 明確回報 `0.1.24` Windows 功能候選實機 Gate 通過。受測候選來自 Commit `a292d1e2cdd4320eb723902f8dbd072d2077a2fd` 的 Windows x64 Run [`34326154074`](https://github.com/JimmyWon1028/fabdev/actions/runs/34326154074)，包含每 PHP 系列 2／4／8 個 FastCGI Worker、預設 4、每 Site 120 秒可修改 timeout，以及 Proxy 新連線預設 120 秒 timeout；此回報尚不包含 `v0.1.24` Tag、Draft 或 Publish 授權。
- 2026-09-09：Repository Owner 明確授權進版與推送 CI；Commit `c66423bd93e878f1d3ada023a60f0716fc602bbf` 將根目錄／Desktop `package.json`、Tauri 設定與 Cargo workspace 四個正式版本來源，以及 `Cargo.lock` 內 13 個 fabDev workspace 套件同步為 `0.1.24`，Agent Protocol 維持 `39`。本機完整 `pnpm test` 通過 Desktop 91、Release 規則 19、Rust 286、macOS Helper 9 項測試，另有 7 項需外部 Runtime／網路環境的 Rust 測試維持 ignored；Cargo workspace check、`pnpm lint` 與 `git diff --check` 通過。Push 觸發的 Windows x64 Run [`34329431684`](https://github.com/JimmyWon1028/fabdev/actions/runs/34329431684) 在 7 分 33 秒內完成，格式、前端、Windows 發布契約、FastCGI worker、MSVC workspace、fabDev Connect、Unsigned NSIS 與兩個 Artifact 上傳全數成功。Artifact `fabDev-Community-Windows-x64` 與 `fabDev-Connect-Windows-x64` 分別為 49,475,987 與 332,547 bytes；本輪未建立 Tag、Draft 或 Publish，也未打包 macOS 或線上 Runtime Package。
- 2026-09-09：Repository Owner 明確授權提交 CI 結果文件、建立 `v0.1.24` Tag、重新打包 Windows x64 與建立 Draft。CI 結果文件 Commit `21bd9787ed5ccb1dd5ff5900df1e1ce2c158b38e` 已推送，Annotated Tag `v0.1.24` 固定在該 Commit。Draft workflow [Run `34330967986`](https://github.com/JimmyWon1028/fabdev/actions/runs/34330967986) 的 Request、Windows x64 建置與 Draft Jobs 全數成功，macOS Job 依指定 skipped；建立 Release ID `385364449`，狀態為 `draft=true`、`prerelease=false`、`published_at=null`。Draft 只有 7 個 App-only Assets，共 50,232,874 bytes，未含線上 Runtime Package、Catalog 或 macOS Asset；Windows Setup 為 49,480,938 bytes、SHA-256 `97fda654b0fcf6fe3159ec9c3fbd5dcc99778c445e89185add34fa7769f5452a`，Connect 為 749,568 bytes、SHA-256 `210d58934da7f17504885a06a5dfbd3ad981dda03f3bc5f1074a4cd8e6ef9792`，App／Stable Manifest SHA-256 為 `92ce9505242fffb4f8a08f8445aa35a4483af724025ebc89d2d49594e454a258`，`publishedAt` 預留為 `2026-09-09T08:45:10Z`。資產上傳後重新下載、checksum／Manifest／NSIS 靜態驗證與明確 Publish 授權仍未完成；公開 Latest 維持 `v0.1.23`。
- 2026-09-09：Repository Owner 明確核准 `v0.1.24` Windows-first Stable Publish。Release ID `385364449` 於 2026-09-09 17:20:48（Asia/Taipei, UTC+8）發布，狀態為 `draft=false`、`prerelease=false`，並成為 Latest Stable。全部 7 個 App-only Assets 已在 Publish 前後由 Draft／未登入公開 URL 重新下載，Asset ID、GitHub digest、大小與位元組均未改變；`SHA256SUMS`、兩份個別 checksum、App／Stable Manifest 逐位元一致性、App `0.1.24`、Protocol `39`、單一 Windows x64 Installer、214 項 NSIS 內容及 Desktop／Agent／Helper／Connect／PHP x64 PE 架構全數通過。公開 Release 頁回傳 HTTP 200，Latest Stable Manifest 與版本 Manifest 一致。Setup SHA-256 維持 `97fda654b0fcf6fe3159ec9c3fbd5dcc99778c445e89185add34fa7769f5452a`，Connect 維持 `210d58934da7f17504885a06a5dfbd3ad981dda03f3bc5f1074a4cd8e6ef9792`，Manifest 維持 `92ce9505242fffb4f8a08f8445aa35a4483af724025ebc89d2d49594e454a258`。遠端 Annotated Tag Object `022a2b8e89033dffd7eb946cdb53a1563428f602` 與 peeled Commit `21bd9787ed5ccb1dd5ff5900df1e1ce2c158b38e` 未移動；目前沒有殘留 Draft Release，未包含 macOS Asset 或線上 Runtime Package／Catalog。
- 2026-09-06：Repository Owner 明確核准 `v0.1.23` Windows-first Stable Publish。Release ID `383486262` 於 2026-09-06 14:40:11（Asia/Taipei, UTC+8）發布，狀態為 `draft=false`、`prerelease=false`，並成為 Latest Stable；Annotated Tag 與 7 個 Windows App Asset ID／大小／digest 均未改變。未登入公開 Latest Release、Stable Manifest 與 Windows Setup URL 均回傳 HTTP 200；Latest Manifest 已切換為 App `0.1.23`／Agent Protocol `38`，只包含 Windows x64 Installer，讓既有 Windows `0.1.22` 依 SemVer 判斷為有更新。全部 7 個公開 Assets 已重新下載，GitHub digest、50,198,752 bytes 總大小、`SHA256SUMS`、兩份個別 checksum 及 App／Stable Manifest 逐位元一致性全數通過；Setup SHA-256 維持 `3a9489167de68e475a987b89e7905edc4453493526aa26c22b5249ed29dde6ba`，Connect 維持 `e93db811f39a3f5f6cc1d23f5c64f3d8897112b6f2dd7673b78de961be930967`。目前沒有待清理的 Draft Release，macOS ARM64 尚未包含於 `v0.1.23`。
- 2026-09-06：Repository Owner 明確授權建立 Tag 與 Draft 後，Annotated Tag `v0.1.23` 固定在 Commit `aaf2b35fe9036a2f761aab2a47362b183152be2c`，Tag Object 為 `bd0ee9587336d128256b8385a23a6b2071c84721`。Windows-first Draft workflow [Run `34015771651`](https://github.com/JimmyWon1028/fabdev/actions/runs/34015771651) 的 Request、Windows x64 建置與 Draft Jobs 全數成功，macOS Job 依固定順序 skipped；建立 Release ID `383486262`，狀態維持 `draft=true`、`prerelease=false`、`published_at=null`。Draft 只有 7 個 App-only Assets，共 50,198,752 bytes，未含線上 Runtime Package、Catalog 或 macOS Asset。全部 Assets 已重新下載，GitHub digest、總表與個別 checksum、App／Stable Manifest 逐位元一致性、App `0.1.23`、Protocol `38`、單一 Windows x64 Installer、NSIS 內容及 Desktop／Agent／Helper／Connect x64 架構均通過。Windows Setup 為 49,446,816 bytes、SHA-256 `3a9489167de68e475a987b89e7905edc4453493526aa26c22b5249ed29dde6ba`；Connect 為 749,568 bytes、SHA-256 `e93db811f39a3f5f6cc1d23f5c64f3d8897112b6f2dd7673b78de961be930967`；App／Stable Manifest SHA-256 為 `1b32897a13f61f916563992c5046136c1f0956de6fbe28cbfe3f37c99e44f6df`，`publishedAt` 預留為 `2026-09-06T06:08:50Z`。Release Notes 已更新，更新後重新確認 Tag、Release ID 與 7 個 Asset ID／digest 均未改變；唯一尚未通過的 Draft checklist 是 Repository Owner 的明確 Publish 授權，公開 Latest 仍為 `v0.1.22`。
- 2026-09-06：Repository Owner 明確回報 Windows `0.1.23` 候選實機 Gate 通過。受測候選來自 Commit `bf35e96` 的 Windows x64 Run [`34014590575`](https://github.com/JimmyWon1028/fabdev/actions/runs/34014590575)，Artifact `fabDev-Community-Windows-x64` 內含 `fabDev_0.1.23_x64-setup.exe`；來源包含穩定性 Commit `75e09cc` 與 ERP PHP 預設 Commit `7987a0e`。此回報完成 Windows 候選 Gate，尚未建立 `v0.1.23` Tag、Windows-first Draft 或 Publish。
- 2026-09-06：Repository Owner 明確授權進版後，Commit `bf35e96` 將根目錄／Desktop `package.json`、Tauri 設定與 Cargo workspace 四個正式版本來源，以及 `Cargo.lock` 內 13 個 fabDev workspace 套件同步為 `0.1.23`；Agent Protocol 維持 `38`，產品功能與資料契約未變。完整 `pnpm test` 通過 Desktop 88、Release 規則 19、Rust 281、macOS Helper 9 項測試，另有 7 項需外部 Runtime／網路環境的 Rust 測試維持 ignored；`pnpm lint`、Cargo workspace check 與 `git diff --check` 通過。Push 自動觸發的 Windows x64 Run [`34014590575`](https://github.com/JimmyWon1028/fabdev/actions/runs/34014590575) 在 6 分 14 秒內完成，格式、前端測試、Windows 發布契約、Rust workspace、fabDev Connect、Unsigned NSIS 與兩個 Artifact 上傳皆成功，Check Run annotations 為空；此結果不等同 Windows 實機驗收。本輪只進版，未建立 Tag、另行打包、建立 Draft 或 Publish。
- 2026-09-06：Commit `1a2c420` 將 Windows x64 CI 的 `actions/checkout`、`actions/setup-node`、`actions/upload-artifact` 與 `pnpm/action-setup` 對齊 Draft workflow 已使用的 Node.js 24 相容版本，全部固定為明確 Commit SHA，並加入防止退回 `@v4` 的 Release 契約測試。本機 Release 規則 19 項、JavaScript 語法、YAML 解析與 `git diff --check` 通過；Windows x64 Run [`34013969200`](https://github.com/JimmyWon1028/fabdev/actions/runs/34013969200) 的 MSVC、前端測試、Windows 發布契約、Rust workspace、fabDev Connect、Unsigned NSIS 與兩個 Artifact 上傳皆成功，Check Run annotations 為空，原 Node.js 20 棄用警告已消失。本輪未進版、建立 Tag、Draft 或 Publish。
- 2026-09-06：未發布基線 Commit `7987a0e` 將 macOS PHP 7.4、PHP 8.2／8.4、Windows 全版本及其他版本 fallback 的「ERP 參數」`memory_limit` 統一為 `256M`，並加入四份模板一致性回歸測試；只改內建預設，不覆蓋既有非空白自訂 `php.ini`。完整 `pnpm test` 在允許本機 loopback／Unix Socket 的環境通過 Desktop 88、Release 規則 18、Rust 281、macOS Helper 9 項測試，另有 7 項需外部 Runtime／網路環境的 Rust 測試維持 ignored；`pnpm lint` 與 `git diff --check` 通過。Push 自動觸發的 Windows x64 Run [`34013444959`](https://github.com/JimmyWon1028/fabdev/actions/runs/34013444959) 在 6 分 7 秒內完成，MSVC、前端測試、Windows 發布契約、Rust workspace、fabDev Connect、Unsigned NSIS 與 Artifact 上傳皆成功；當時仍有的 GitHub Actions Node.js 20 dependency 棄用警告已由後續 Commit `1a2c420` 消除。本輪未進版、建立 Tag、Draft 或 Publish。
- 2026-09-03：`0.1.22` Windows-first 原始碼候選已完成第一批修正，但尚未觸發 Windows CI、建立安裝包、Tag 或 Release。每條 Proxy Connection 新增獨立的上游回應逾時設定；留空或 `0` 使用預設 60 秒，`1`～`360` 秒有效，TCP connect timeout 與等待 response headers 的 timeout 已分離，response headers 到達後的 streaming body 不受此設定中斷。定期 Health Check 採分散起始時間、連續 3 次失敗才 Degraded、連續 2 次成功才恢復，並只在狀態轉換時寫入已遮罩 Target 的診斷紀錄。Windows PHP-CGI 不再查詢只適用 Unix PHP-FPM 的狀態端點，避免持續 404；Site HTTP／PHP 路徑未變。Agent Protocol 已同步升為 38，App 版本來源均為 `0.1.22`；本輪未修改、建置或上傳 Runtime Package／Catalog，也未執行 macOS 補版或打包。
- 2026-09-03：`0.1.22` 第一批本機自動驗證通過 Desktop 76 項、App-only Release 18 項、Core／Proxy 47 項、Services／Agent／CLI 85 項測試，以及受影響 Rust crates Clippy、TypeScript typecheck、rustfmt 與 `git diff --check`。另有 3 項需實體 Runtime 的既有測試維持 ignored。macOS 主機的完整 Windows MSVC 交叉檢查停在第三方 `ring` 與 bundled SQLite 缺少 Windows C 標頭，需由 Windows GitHub Actions 正式驗證；未因此執行 macOS 建置或人工安裝／移除流程。
- 2026-09-03：`v0.1.21` App-only Release 已完成 Windows-first Publish 與同版 macOS ARM64 補齊，沒有改版、移動 Tag 或重建 Windows Binary。Release ID `381793140` 維持 `draft=false`、`prerelease=false`，發布時間為 2026-09-03 14:47:20（Asia/Taipei, UTC+8），Latest Manifest 為 App `0.1.21`／Agent Protocol 37，包含 Windows x64 Setup 與 macOS ARM64 DMG。9 個實際上傳 Assets 已從公開 URL 全部重新下載並逐位元比對，`SHA256SUMS` 與三份個別 checksum 全數通過；Windows Setup 為 49,382,713 bytes、SHA-256 `ff5d5f82085d3e10fbd1cc7ed1ae9c6bf018005c832aa8810d2e22d3a4a8bf34`，macOS DMG 為 99,977,611 bytes、SHA-256 `299c7b9957104d7e935dcd66210495fb05006163eb92a8b3138fdabe84bd9d56`，Connect 為 749,568 bytes、SHA-256 `1f3eeee8ccf4c667eba1f5b041132c144e311b4392faa8361740a42d8c77be56`。DMG Disk Image、28 個內層 checksum、App／Build `0.1.21`、ARM64 Desktop／Agent／CLI 與既有 ad-hoc 簽章均通過；未加入 Developer ID、notarization、stapling 或 Hardened Runtime。依發布驗收沿用規則，沒有重跑兩平台安裝／啟動／移除人工流程。
- 2026-09-03：公開儲存庫 [`JimmyWon1028/fabdev-runtimes`](https://github.com/JimmyWon1028/fabdev-runtimes) 已接管選裝 Runtime。Latest [`catalog-v3`](https://github.com/JimmyWon1028/fabdev-runtimes/releases/tag/catalog-v3) 於 2026-09-03 14:11:54（Asia/Taipei, UTC+8）發布；`fabdev-runtime-v2.json` 為 9,235 bytes、SHA-256 `abfdd876bee9b59d828d74452c26f32e5a0720e63d698b35e497081c0bb92676`，`catalogSequence=3`、最低 App `0.1.21`、最低 Agent Protocol `37`、到期時間 `2027-03-02T23:59:59Z`，列出 Windows x64 7 項與 macOS ARM64 4 項。`catalog-v2` 移除 Node.js 20.20.2、`catalog-v3` 恢復的用戶端重新整理與安裝流程均由 Repository Owner 回報測試 OK；恢復只重用 `catalog-v1` 的 Package URL、大小及 SHA-256，沒有重新打包或上傳 Package。
- 2026-09-03：Repository Owner 已明確核准 `v0.1.20` Stable Publish。Release ID `381210149` 於 2026-09-03 06:32:33（Asia/Taipei, UTC+8）發布，狀態為 `draft=false`、`prerelease=false`，並成為 Latest Stable；30 個 Windows x64／macOS ARM64 Assets 均保留。未登入 Release 頁面、Latest Stable Manifest 與 Runtime Catalog 均回傳 HTTP 200；Manifest 固定為 App `0.1.20`、Agent Protocol 36、Runtime Catalog sequence 14，並同時列出兩平台 Installer 與 Windows 6＋macOS 4 共 10 個 Runtime。本次文件整理未重新下載大型 Installer 或 Runtime，也未重跑安裝、啟動、更新與移除流程。
- 2026-09-03：依 Repository Owner 明確授權，將既有 Windows-only `v0.1.20` Draft 補齊 macOS ARM64。前兩次 macOS Jobs 均成功，最後 Draft Gate 分別揭露更新 Notes 時未明確保留 Tag，以及續跑時仍固定要求 20 個既有 Assets；Commit `437be40`、`633ea9f` 已修正為保留 `tag_name=v0.1.20` 並可從 20／30 Assets 安全續跑。完整修正版 GitHub Actions [Run 33646813350](https://github.com/JimmyWon1028/fabdev/actions/runs/33646813350) 於 2026-09-03 00:10:29（UTC+8）完成，Request、macOS bundled／online Runtime、sidecar、完整測試、lint、Unsigned Community DMG、Artifact 與 Draft Jobs 全數成功，Windows Jobs 均為 skipped。補齊完成當下 Release ID `381210149` 含 30 個跨平台 Assets、685,491,934 bytes，狀態仍為 `draft=true`、`prerelease=false`、`published_at=null`。CI 最後 Gate 重新下載全部 30 個 Assets，`SHA256SUMS` 內 13 個主要檔案、13 份個別 checksum、App／Stable Manifest 逐位元一致性、Windows x64／macOS ARM64 Installer、Windows 6＋macOS 4 共 10 個 Runtime、Catalog sequence 14 與 minimum App `0.1.20` 均通過。`SHA256SUMS` SHA-256 為 `d409ea736226e66b494ba4314cbcdddc9fa0dbad1f2cac10f064d31abf0f0b08`，App／Stable Manifest 為 `54b77c2a39850cf1ce27e1324c5c0825ca98de2a57f991e30847650e93ebd979`，Runtime Catalog 為 `141e992b94463332edbe63211ade7ac39b7a0c8d0d86cdb46768f37d2e7a132f`，macOS DMG 為 `2a8574b94193cbee6711222d529976ca77981c3ac37e49dd417b41e8aec44c87`，Windows Setup 維持 `0344df9ae72aa2dcb306510e137c069e3e213ca50deca9ebc28b4bd5b733fbc7`。macOS 保持既有 ad-hoc Community 規格，未加入 Developer ID、notarization、stapling 或 Hardened Runtime；依規則未重跑 macOS 或 Windows 實機安裝／啟動／移除。當時 Draft checklist 的資產與 Manifest 驗證已勾選，Publish 核准仍未勾選，公開 Latest 仍為 `v0.1.19`；後續 Stable Publish 記錄見上一項。
- 2026-09-02：Windows-only `v0.1.20` Draft 已建立並完成資產驗證。GitHub Actions [Run 33625130392](https://github.com/JimmyWon1028/fabdev/actions/runs/33625130392) 固定使用 Commit `441972ea02d5d78d675e952b0dee1d2d14bb1a97`；Request、Windows x64 Runtime、Windows Installer 與 Draft Jobs 全數成功，macOS ARM64 Job、Artifact 下載及跨平台 Manifest 步驟均為 skipped。Release ID `381210149` 維持 `draft=true`、`prerelease=false`、`published_at=null`，建立時間為 2026-09-02 19:31:54（UTC+8），共 20 個 Windows-only Assets、319,688,655 bytes，沒有 macOS Asset。全部 Assets 重新下載後，GitHub API digest `20/20`、`SHA256SUMS` 的八個主要 Assets 及八份個別 `.sha256` 均通過；App／Stable Manifest 逐位元一致，版本 `0.1.20` 且只有 Windows x64 Installer。Runtime Catalog sequence 14、minimum App `0.1.20`，包含 PHP 三版、MariaDB、Node.js 兩版共六個 Windows x64 Runtime，Catalog validator、Archive gzip、單一版本根目錄、實體大小與 SHA-256 均通過。`SHA256SUMS` SHA-256 為 `cde3366ac331f861d80ba02b12dfee9c6f94aa1bb8b79afe83a6e20b023343c8`，App／Stable Manifest 為 `907ba0bc8cbef919ad28b598c875fc0b7196a9d617c9d2afa56d014b620bc4d0`，Runtime Catalog 為 `926147f79c64b667ac3e4dc36b05fd3fbb30e549b059679dc942f42d86cc7057`，Windows Setup 為 `0344df9ae72aa2dcb306510e137c069e3e213ca50deca9ebc28b4bd5b733fbc7`。Manifest 產生時間為 2026-09-02 19:32:09（UTC+8）；Release Notes 已記錄沿用 Repository Owner 的 `0.1.20` Windows 功能與版本 Gate，Publish 核准仍未勾選，公開 Latest 仍為 `v0.1.19`。
- 2026-09-01：[`v0.1.17`](https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.17) 已發布為 Latest Stable Release，Release ID `380491300`，`draft=false`、`prerelease=false`、發布時間 `2026-09-01T13:26:54Z`；Tag 固定在 Commit `533877cc4b3f05d5d8df94aa99758fefaf16735c`。GitHub Actions [Run 33504988884](https://github.com/JimmyWon1028/fabdev/actions/runs/33504988884) 的 Windows x64 Runtime／NSIS、macOS ARM64 Runtime／DMG 與 Draft 組裝 Jobs 全數通過。Release 共 30 個 Assets、685,454,665 bytes；Publish 前全部重新下載後，GitHub API digest `30/30` 逐筆一致，`SHA256SUMS` 內 13 個主要 Assets 與 13 份個別 checksum 全數通過。App／Stable Manifest 逐位元一致，版本 0.1.17、Stable channel、Windows x64 與 macOS ARM64 兩個安裝包；Runtime Catalog sequence 11、minimum App 0.1.17、Protocol 36，含 Windows 6＋macOS 4 共 10 個 Runtime，12 個 Manifest 實體引用的大小、SHA-256 與正式 `v0.1.17` URL 全數一致。`SHA256SUMS` SHA-256 為 `8126ffe9d0a26cb40e6fbda2436d8539fb591f16dd1b13c8edd1aa7f5f146c9f`，App／Stable Manifest 為 `7f6262570c37580bcf0facd4709e5f61f63e6b92cba07fe229fcc208812c978f`，Runtime Catalog 為 `10ec4acbb51e484a3dbf03f19350121c337d5e6feae32ca774586913c657da8e`，DMG 為 `880c912939a6bef47f22f4e71bcdb59b571ad78348d8fd786ea5c267b4724f56`，Windows Setup 為 `40cdd199305d10649279e068058e55c78088d15aeea05917405443ac65589c3d`。DMG `hdiutil verify`、內部 27 筆 checksum、App／Agent／Helper／CLI 簽章與 0.1.17 版本均通過；四份內建 Runtime descriptor 大小／SHA-256 一致，366 個 Runtime Mach-O 全為 ARM64、簽章有效且無 Homebrew／`/usr/local` 執行期依賴。Windows NSIS 可解出 214 個項目，Desktop／Agent／Helper 與 PHP 均為 x64；VC Runtime 安裝前檢查回歸測試通過。依既定分工不重跑 Windows 或 macOS 實機安裝／更新／移除。Publish 後 Release、Latest、App／Stable／Runtime Manifest 均由未帶 Token 的公開 URL 回傳 HTTP 200，Windows Setup／macOS DMG Range 回傳 HTTP 206 且總大小分別為 49,340,299／100,969,057 bytes；公開 Manifest Hash 與 Publish 前驗證值一致，Latest 指向 `v0.1.17`。Repository 目前沒有待清理的 Draft。
- 2026-09-01：依明確重新打包授權，以 Commit `80033bb971015a88eeb95d08e5fcf54c58a43cec` 建立本機 `fabDev-Community-0.1.17-macos-arm64.dmg`，99,680,458 bytes，SHA-256 `7a5ec3c2ab0e9d290518c251aecd5945e8134c905bd1a22fbfd4135f23ef732f`。`pnpm test`、`pnpm lint`、`hdiutil verify`、DMG 內 27 個 `SHA256SUMS`、App／CLI／Helper 簽章、App／Build／CLI／Agent 0.1.17 及 Desktop／Agent／Helper／CLI ARM64 均通過。內建 Runtime 僅含 dnsmasq 2.93、Nginx 1.30.4、PHP 7.4.33 與 PHP 8.2.33；四份 descriptor 大小／SHA-256 逐筆相符，共 369 個 Runtime Mach-O 皆為 ARM64，未發現 Homebrew／`/usr/local` 執行期依賴。本候選未安裝、未上傳，也未建立 Tag 或 Release。
- 2026-09-01：`0.1.17` Windows 替代候選 Commit `cfd9f22f024f29960ed1416c06af0e8af4f5f745` 的 Windows x64 [Run 33500683364](https://github.com/JimmyWon1028/fabdev/actions/runs/33500683364) 全數成功；NSIS 含 214 個封裝項目，Desktop、Agent、Windows Helper 與 Connect 均為 x64 PE，版本與 Runtime Manifest 通過靜態驗證。Repository Owner 後續保留原始 190-byte `my.ini` 失敗現場安裝替代候選，MariaDB 已能自動清理已知半成品並完成重新初始化，Gate 4 實機測試回報通過。候選仍僅存在 Actions artifact，尚未建立 Tag 或 Release、未發布。
- 2026-09-01：[`v0.1.15`](https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.15) 已發布為 latest Stable Release，Release ID `380254567`，Tag 固定在 Commit `e121d44c27d671097bd44c7806ee37f085988d42`。GitHub Actions [Run 33473901421](https://github.com/JimmyWon1028/fabdev/actions/runs/33473901421) 的 Windows x64 Installer／Connect／六個 Runtime、macOS ARM64 DMG／四個 Runtime、驗證與 Draft Jobs 全數通過。Release 共 30 個 Assets、685,584,720 bytes；全部重新下載後通過 `SHA256SUMS`、13 份個別 checksum、兩份逐位元一致 App Manifest、Runtime Catalog sequence 9／minimum App 0.1.15、10 個 Runtime gzip 與 Manifest 內 12 個實體資產的大小／SHA-256／URL 逐筆比對。`SHA256SUMS` SHA-256 為 `532bb14641b7b5a443a48622edce58266b97107040da1b1068389e503e1ed7e2`，App／Stable Manifest 為 `5a95b8b8d17e685bf03dd7b85a0d6c1d8da069b4986f4f963536d5230f40c1a6`，Runtime Catalog 為 `9223436f338df5c76609f7bf1b410bdce72cdce94b63ac0e76566e12c9da5690`，DMG 為 `a03dfa809798afbd8730ed64e78f781d069dc22768c3587b276408ac0da62f95`，Windows Setup 為 `77601f7453ffaada6182a09d60d5b36f208c3058a3fb8b3daf652964060567cc`。DMG `hdiutil verify`、內部 checksum、App／Helper codesign、版本 0.1.15 與 Desktop／Agent／Helper ARM64 均通過；Windows NSIS 可解出 x64 Desktop／Agent／Helper。Publish 後 Release、latest、Stable／Runtime Manifest 均由未帶 Token 的公開 URL 回傳 HTTP 200，Setup／DMG Range 回傳 HTTP 206，兩份公開 Manifest 與 Draft 驗證檔逐位元一致，latest 指向 `v0.1.15`；沒有待清理的 Draft。
- 0.1.15 修正 Windows Proxy 網域未同步至 Hosts、導致部分 Windows x64 VM 無法解析 Proxy `.test` 網域的問題；Agent 會經白名單 Helper 維護獨立 Proxy Hosts 區塊，設定更新、移除、狀態還原與解除安裝都會同步清理。Windows NSIS 另在複製檔案前檢查 Microsoft Visual C++ 2015-2022 x64 Runtime／`VCRUNTIME140.dll`，缺少時開啟官方下載並中止本次安裝，讓使用者安裝 prerequisite 後重試。Repository Owner 已在 Windows x64 VM 驗證 VC Runtime 缺失引導、重試安裝與 Proxy 連線通過；macOS 安裝程序未變，依既定規則沿用先前人工生命週期驗收。
- 2026-09-01：[`v0.1.14`](https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.14) 已發布為 latest Stable Release，Tag 固定在 Commit `279f030c6aaa252ba38406f0c069d549950069fa`。GitHub Actions [Run 33462756426](https://github.com/JimmyWon1028/fabdev/actions/runs/33462756426) 的 Windows x64 Installer／Connect／六個 Runtime、macOS ARM64 DMG／四個 Runtime、驗證與 Draft Jobs 全數通過。Release 共 30 個 Assets、685,358,353 bytes；全部重新下載後通過 `SHA256SUMS`、13 份個別 checksum、兩份逐位元一致 App Manifest、Runtime Catalog sequence 8／minimum App 0.1.14、10 個 Runtime gzip 與 DMG `hdiutil verify`。`SHA256SUMS` SHA-256 為 `858a9c7d2f5749e68b87b9f8aa96f0224bfc88412991c1f583d9657c9f95c6a9`，App／Stable Manifest 為 `3409e7e67a620571d3e7bfcca086582b52071ed541928ace76acd9b3949f3ebf`，Runtime Catalog 為 `8f2b525b9041ba6bec41b37957836fa6c6fbc7a593d707cb6f4ce67818c194fe`，DMG 為 `faf8708d840690f9ee68e1fe5d00d935046a0e71e1adb0c7ffd0edf99e7857b8`，Windows Setup 為 `a999a72190ecb5c660a0134367a560cc49dd0e1fda361ed16ad2a26f528aa49a`。Publish 後 Release、latest、App／Runtime Manifest 均由未帶 Token 的公開 URL 回傳 HTTP 200，Setup／DMG Range 回傳 HTTP 206，latest 指向 `v0.1.14`；沒有待清理的 Draft。
- Windows VM 已以既有 0.1.12 從公開 Stable Feed 偵測、下載並驗證 0.1.14 Setup。按「重新啟動並更新」後，0.1.12 主視窗與 Agent 退出，但 Setup 沒有啟動，磁碟版本維持 0.1.12，重現 Repository Owner 回報；原因是第一次交接仍由已安裝的 0.1.12 舊 launcher 執行，0.1.14 安裝包無法反向改寫舊 App 程式碼。同一個已驗證 Setup 以 `/UPDATE /P /R` 手動覆蓋後成功自動重啟，Desktop／Agent 畫面版本 0.1.14、Desktop 檔案版本 0.1.14、`demo.test` HTTP 200、原 SQLite 24,576 bytes 與 `demo.test.conf` 均保留，DNS／Nginx／PHP-FPM／Proxy 恢復運行。
- 0.1.14 已加入 Windows 獨立 PowerShell launcher、ready-file handshake、launcher log 與下載取消 Command／UI；完整 `pnpm test`、`pnpm lint`、`git diff --check`、Windows MSVC Actions 及 Windows updater／Desktop 回歸測試通過。0.1.12 本身不會顯示停止下載；0.1.14 發布後已是最新版本，無法在不偽造或替換公開 Stable Feed 的情況下實測「0.1.14 發起下一版更新」及下載中途取消，兩項保留至下一個公開 Patch 做 VM UI 驗收。macOS 本次只重新打包與驗證 DMG 映像，依 Repository Owner 指示不重跑安裝／啟動／移除或完整 Runtime／HTTPS 人工流程。
- 2026-09-01：[`v0.1.13`](https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.13) 已發布為 latest Stable Release，Tag 固定在 Commit `e35d894c9a5ccf287b9c581db1ce12ff09c0d942`。Release 共 30 個 Windows x64／macOS ARM64 Assets、683,496,859 bytes；Draft 全部重新下載後與上傳前集合逐位元一致，`SHA256SUMS` 與 13 份個別 checksum、兩份相同 App Manifest、10 項 Runtime Catalog sequence 7、全部 Runtime Archive gzip 與 DMG `hdiutil verify` 均通過。`SHA256SUMS` SHA-256 為 `8540668dcf5c8326e23bd35852a150c8a646d066ac4ee8d7419a28374e3a285f`，App／Stable Manifest 為 `b76157c0a76d235a8afee065dd3388bfae7890071cfeaa77612cdc1ede5f6f9d`，Runtime Catalog 為 `05c32631e430c335b00453e61c154a46401f0afdce221448dbc309f13511d2f7`。Publish 後 Release 頁、Stable／App／Runtime Feed、總表、DMG 與 Windows Setup 均以未帶 GitHub Token 的公開 URL 回傳 HTTP 200，latest 指向 `v0.1.13`。
- 第一次雙平台 workflow [Run 33446761377](https://github.com/JimmyWon1028/fabdev/actions/runs/33446761377) 的 Windows Node.js／MariaDB Runtime 與 Windows App／PHP／Connect／NSIS Jobs 全數通過；macOS Job 只因 PHP 7.4 打包階段健康檢查使用 PHP 8 才提供的 `str_contains()` 而停止。健康檢查已在本機 Commit `72573ab` 改為 PHP 7.4 相容的 `strpos(...) === false` 並以真實 PHP 7.4.33 FPM 通過；這不是 App 或 Runtime 執行期修改，因此依 Repository Owner 決定不重新打包，沿用已驗證的 `0.1.13` Windows CI 產物、macOS DMG 與 P4 Runtime 候選完成 Draft／Publish。
- 2026-09-01：Windows x64 與 macOS ARM64 的四個正式版本來源及 13 個 Cargo workspace lock entries 已同步為 `0.1.13`。完整 `pnpm test` 已在允許 localhost bind 的環境通過，`pnpm lint`、shell syntax、版本一致性與 `git diff --check` 亦通過。本機重新打包的 `fabDev-Community-0.1.13-macos-arm64.dmg` 為 99,708,248 bytes，SHA-256 `c6b91f5b735a8ab447bed9eb4a89808dfd633c1ce5d38eba51973146c3f0c9c7`；外層 checksum、`hdiutil verify`、App／Build `0.1.13`、深層 ad-hoc codesign 與 Desktop／Agent／CLI ARM64 架構均通過。依 [`AGENTS.md`](../AGENTS.md) 的既定規則，因安裝與更新程序未變，本版不重跑兩平台安裝／啟動／移除、完整 Runtime／HTTPS 人工流程或 Windows VM smoke test。
- 2026-09-01：macOS ARM64 P4 未標 Tag 候選已完成。以 `fabDev-Community-0.1.12-macos-arm64.dmg`（SHA-256 `ef08dc127989c244982ee5ca6a8e2d1fad7088a496b68eece4f90a21dc7b632b`）完成移除舊 App／資料後的乾淨安裝，App、Agent、Helper、唯一 `demo.test`、DNS、Nginx、PHP 8.2 與固定 80 入口正常；另從封裝版 `v0.1.3` 覆蓋至 `0.1.12`，原 Site ID、Demo 檔案 SHA-256、受管 `php.ini` SHA-256 與自訂標記均逐位元保留，更新後 HTTP 200／PHP 8.2.33。
- macOS Runtime Desktop UI 已從 sequence 7 本機 Catalog 實際下載並安裝 PHP 8.4.24、MariaDB 12.3.2、Node.js 20.20.2／24.20.0。PHP 下載在 56% 人工中斷後保留 28,704,768-byte `.part`，重試送出 `Range: bytes=28704768-`、收到 `206 Content-Range` 並從原進度完成；Updater 已補上 macOS `.part` 保留、既有前綴雜湊、Range 驗證、伺服器忽略 Range 時安全重啟，以及中斷續傳／忽略 Range 回歸測試。
- MariaDB 已完成 Socket／TCP 登入、停止／重啟、資料列持久性、Quit 暫停與 App 重開後依使用者偏好自動恢復。實機發現啟動時只重寫使用中的 PHP 8.2 設定、未同步已安裝但未啟用的 PHP 8.4；已改為每次 MariaDB 連線來源切換都重新產生所有已安裝 PHP minor 的 FPM 設定，再只重啟使用中的版本，8.2／8.4 `mysqli` 與 `PDO MySQL` 均自動指向 Managed Socket，停止後回復 System Socket。
- Node.js 20／24 的隔離 `node`／`npm`／`npx`／`corepack` 執行、20 → 24 全域切換、動態 `current` 與完整停用還原均通過。實機發現只寫 `.zprofile` 會被互動式 shell 後載入的 Homebrew／Herd `.zshrc` PATH 蓋過；macOS 終端整合已改為在 `.zprofile` 與 `.zshrc` 各維護單一可還原標記。login 與 interactive login shell 都解析到 fabDev 20.20.2／24.20.0，停用後兩個檔案 SHA-256 完整回復且四個 shim 全數移除。
- `demo.test` 已切換至 PHP 8.4.24，Agent 8080 與 Helper 固定 80 均 HTTP 200；啟用 HTTPS 後 HTTP 301、固定 443 HTTPS 200、SNI、`DNS:demo.test` SAN、CA chain、Login Keychain 信任及 CA／Site 私鑰 `0600` 均通過。Start → Stop 無殘留 → Start、服務與 MariaDB 運行中直接 `Command+Q`、backend Port／PID／Socket 清理、App 重開後 Web／MariaDB／PHP 8.4／HTTPS／資料自動恢復均通過；驗收後 Web 與 Managed MariaDB 已正常停止、3306 已釋放，隔離測試 CA 亦依精確 SHA-256 Fingerprint 從 Login Keychain 移除。
- 本輪完整 `pnpm test` 已在允許 localhost bind 的環境通過，包含 Desktop 69、Release 11、Platform 11、Services 49、Updater 19 與 macOS Helper 9 項測試；`pnpm lint`（Vue typecheck、rustfmt、Clippy、Swift lint）及 `git diff --check` 亦通過。未 Commit、Push、Tag、建立 Draft 或 Publish。
- 2026-09-01：ARM64 最後發布閘門已完成唯讀 Assets 基線。從公開 `v0.1.12` Stable Release 重新下載 20 個 Windows Assets，原 `SHA256SUMS` 的 Setup、Connect 與六個 Runtime 全數通過；再與已驗收的 10 個 macOS DMG／Runtime Assets 組成 30 檔雙平台集合。Windows 八個 binary 與公開檔逐位元一致，macOS 五個 binary 與 P4 候選逐位元一致；雙平台 App Manifest 保留原 Windows 發布時間並同時列出 Windows x64／macOS ARM64，Runtime Catalog sequence 7 含 Windows 6＋macOS 4 共 10 項，SHA-256 `6acfbc2586c061c68f3ed7ae2be98af629cf6225d8ec189e91e667645123c8a4`，DMG `hdiutil verify` 通過。最終集合共 30 檔、683,488,548 bytes；`SHA256SUMS` SHA-256 為 `d08f6aecce204804568d8a2cd88c2a8cc8bb7322c8fab6b373d317b7545e94ca`，App／Stable Manifest SHA-256 為 `73ae4f2ee0743a2d63c8bbcb71e14d779726348cc565e0c5beee83482c728939`。未上傳或替換任何遠端 Asset。
- 同次盤點確認 `v0.1.12` 已是公開、非 Draft Stable Release，現有 workflow 會明確拒絕同 Tag 再建 Release；公開 Tag 也固定在本輪未提交 macOS 修正之前。不得移動已公開 Tag，亦不得將無對應 Tag commit 的 dirty-worktree 產物直接補入 Stable Release。安全發布路徑需使用下一個同時包含 Windows 與 macOS 的共同 Patch 版本，待 Repository Owner 明確確認版本後才可 Commit、Push、Tag、重新打包、建立 Draft 或 Publish。
- 2026-08-31：已安全同步 `origin/main` 的 `v0.1.12`，並保留本機 macOS P1 修改及 `backup-before-v0.1.12-sync-2026-08-31` 備份 Stash。重新打包的 `fabDev-Community-0.1.12-macos-arm64.dmg` 為 99,705,414 bytes，SHA-256 `ef08dc127989c244982ee5ca6a8e2d1fad7088a496b68eece4f90a21dc7b632b`；外層 checksum、App 0.1.12、Desktop／Agent arm64、深層 ad-hoc codesign 與 DMG 內部 `SHA256SUMS` 全數通過，內建 Runtime 仍只含 dnsmasq 2.93、Nginx 1.30.4、PHP 7.4.33／8.2.33。
- macOS ARM64 sequence 7 本機 Runtime 候選已重新由固定官方來源建立並完成實際健康檢查：PHP 8.4.24 為 51,047,476 bytes、490 個條目、SHA-256 `3aad33ef06f1770d6781b38778333eef44e0ee99050c02b47a5dcab3f1e6f900`；MariaDB 12.3.2 為 117,748,526 bytes、1,032 個條目、SHA-256 `762bcafdb63525ec7e6491defa4031248e752e8d6d75726b65080f813e28a23a`；Node.js 20.20.2 為 41,960,455 bytes、5,370 個條目、SHA-256 `d4a011ec50b2081e74497a62ede70fc7585de4ab705eeae9be9347887d52f8dd`；Node.js 24.20.0 為 53,393,422 bytes、5,888 個條目、SHA-256 `a2a05bda3cdfb2bc33305dd377810b19915bf6adf480d683e0aa5639d7688583`。四個 Archive 均為單一版本根目錄，PHP CLI／擴充／FPM FastCGI、MariaDB 初始化／Socket SQL／停止清理及整包 minimum OS 檢查通過。
- Draft Release workflow 已恢復 macOS ARM64 Job：同時建立 DMG 與四個線上 Runtime，與 Windows 六個 Runtime 一起產生 30 個 Release Assets 及單一跨平台 Catalog，仍只允許手動 Draft 且沒有 Publish 路徑。以 `v0.1.12` 六個公開 Windows Archive 完成 size／SHA-256 重驗後，真實 sequence 7 Catalog 共 10 項（Windows 6、macOS 4）、minimum App 0.1.12、Protocol 36，SHA-256 `6acfbc2586c061c68f3ed7ae2be98af629cf6225d8ec189e91e667645123c8a4`；macOS 本機 Release 候選 14 個檔案的總表與個別 checksum 全數通過。整合腳本已將 staging／output 正規化為絕對路徑，避免 Cargo Catalog 階段遺失相對輸入。完整 `pnpm test`、`pnpm lint`、workflow YAML、shell syntax 與 `git diff --check` 均通過；Desktop 69、Release 11、Runtime 22、Agent 23 與 macOS Helper 9 項測試通過。本輪未 Commit、Push、Tag、建立 Draft 或 Publish。
- 2026-08-31：`v0.1.12` 已發布為最新 Windows x64 Stable Release：<https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.12>。GitHub Actions Run `33389051643` 全數通過；20 個 Draft Assets 約 321 MiB，重新下載後通過總表、八份個別 SHA-256、App Manifest、Runtime Catalog sequence 6 與六個 Runtime Archive 完整性驗證。公開 Stable／Runtime Feed、Setup、PHP 7.4／8.2 端點均由匿名 URL 驗證成功。
- Windows VM 已由 `0.1.11` 使用 `/UPDATE /P /R` 原地覆蓋至 `0.1.12` 並自動重新啟動；唯一 `demo.test`、Site ID、PHP 8.2、全域 PHP 8.2.33 與設定檔雜湊均保留，Agent `0.1.12`／Protocol 36 與 HTTP 200 通過。Publish 後再實際移除並由公開 Catalog 重新下載安裝 PHP 7.4.33／8.2.33，兩版大小、SHA-256、CLI、`mysqli`、`pdo_mysql` 及移除標記清除均通過，最後恢復全域與 Site PHP 8.2。
- 2026-08-31：macOS ARM64 P1 Runtime 對齊已完成主要本機實作。PHP 8.4.24、MariaDB 12.3.2、Node.js 20.20.2／24.20.0 已具 Community Package 模式、固定官方 SHA-256／PGP 完整 Fingerprint、單一版本封裝根目錄、個別 checksum、整包 Mach-O minimum OS 強制檢查與完整 macOS Runtime Catalog 產生／驗證流程；整合腳本只建立本機輸出，不執行 Git、Tag、Draft 或 Publish。
- macOS Node.js 20／24 已支援並存安裝、更新、移除、全域版本切換與動態 `node`／`npm`／`npx`／`corepack` shim；`.zprofile` 與 `.zshrc` 各使用獨立可還原標記，確保互動式 shell 後載入的外部 PATH 不會蓋過 fabDev，shim 每次執行都解析 `runtimes/node/current`，停用後完整還原且不修改或接管 Homebrew、nvm、Herd 或系統 Node.js。
- MariaDB 線上更新改為執行中可安全更新：Agent 暫時停止服務但不改寫使用者啟動偏好，保留 Data／Config／Log，成功後使用新 active Runtime 重新啟動並立即重套 PHP MariaDB 連線；安裝或啟動失敗時恢復原 active Runtime，回滾測試確認既有資料、設定與 Log 不受影響。
- 四個真實 macOS ARM64 Runtime Archive 已由 Agent 忽略型整合測試完成解壓、並存安裝、active 狀態與 binary 健康檢查；Rust Runtime 21 項、Agent 一般 23 項與真實 Archive 1 項、Platform 11 項、Desktop 68 項、Release 規則 11 項、Vue production build、Clippy、shell syntax 與 Catalog sequence 901 驗證均通過。Node.js 24 官方 binary 的最低系統為 macOS 13.5，Catalog 已標記 `minimumOsVersion: 13.5`，Agent 會依目前 macOS 版本隱藏不相容套件。
- PHP 8.4.24 macOS ARM64 Community Runtime 已改由固定版本與 SHA-256 的官方原始碼建立隔離相容依賴，不再複製 Homebrew Runtime library 或 ImageMagick module。隔離候選的 31 個 Mach-O 全部為 macOS 13.0 或更早、外部依賴引用為 0；CLI 擴充、Imagick PNG、IMAP、Tidy、FPM 設定與實際 FastCGI PHP request 均通過。另以獨立 loopback 高位 Port 完成 bundled Nginx → PHP-FPM → PHP 8.4.24 Site HTTP 驗收，正常停止後 Nginx／FPM／Port／Socket／暫存目錄均已清理；使用已占用 Port 的預期失敗案例亦未留下暫存狀態。候選 Archive 為 51,039,206 bytes、493 個條目、單一 `8.4.24/` 根目錄，SHA-256 `c2231dac90b7cca407ed2ecc05e7a86511dbb40e6980e8d71b993e150bdf0afa`；這是隔離本機驗收候選，不是公開 Asset。
- PHP 真實候選另已通過隔離 Online Agent Protocol：本機 Catalog 驗證及 accepted state、正式 pending cache、Queued → Verified、`InstallDownloadedRuntime`、解壓與固定健康檢查均成功，安裝 8.4.24 時保留原 active 8.2.33。將 verified cache 內容篡改後，安裝前 SHA-256／大小重驗會拒絕候選、不建立 8.4.24 Runtime，active 版本保持不變；Runtime 安裝錯誤現在保留完整 anyhow error chain，Desktop 可顯示實際失敗原因。
- 同一 PHP 候選已由 updater 透過實際 loopback HTTP 串流完整 51,039,206 bytes，走正式 `.part` 寫入、大小／SHA-256 驗證與 atomic finalize，再接續 Online Agent Protocol 安裝測試；`validate-macos-php-online-flow.sh` 可重複執行此隔離流程。
- PHP 8.4.24 已再以獨立 `fabDev Runtime Test.app`、全新隔離 Application Data 與 Computer Use 完成 Desktop UI 驗收：Catalog sequence 903 由 `127.0.0.1` 高位 Port 實際 GET，UI 顯示 48.7 MiB／SHA-256 與兩次 Unsigned Community 確認，下載、100% 進度、安裝前重驗、解壓及固定健康檢查均成功。安裝後及 App 重啟後皆顯示 8.4.24 已安裝；`current`／全域 PHP 保持 8.2.33，`demo.test`、`demo2.test`、`tei.test` 仍使用 8.2。隔離 App／Agent／PHP-FPM／Feed 均已停止，正式 App／Agent PID 與 53535／8080／8443 listener 未變。此驗收不等同公開 GitHub Feed 的外部網路下載。
- 隔離 Desktop UI 安裝後，另由正式 App 正常退出釋放 53535／8080／8443，再讓同一 `fabDev Runtime Test.app` 與隔離 Agent 接手固定後端 Port。`demo.test` 經 UI 從 PHP 8.2 切換至 8.4；Helper 固定 53 Port 解析為 `127.0.0.1`，Agent 8080 與 Helper 固定 80 Port 皆回應 HTTP 200、`X-Powered-By: PHP/8.4.24`，Document Root 指向隔離 Site。驗收後 Site 已還原 PHP 8.2，隔離 App／Agent／dnsmasq／Nginx／PHP-FPM 均停止；正式 App 已重新啟動並恢復 Agent 已連線、服務運行及 `demo.test` HTTP 200／PHP 8.2.33。
- 已依明確重新打包授權建立本機 `fabDev-Community-0.1.11-macos-arm64.dmg`，大小 99,706,401 bytes、SHA-256 `95edd7c8e0f59a5f13be175af0d55c2245004b52c563006f551733173554e239`。DMG 為唯讀壓縮 UDZO；掛載後內部 `SHA256SUMS` 全數通過，App 深層 ad-hoc 簽章有效，Desktop／Agent／Helper／CLI 均為 arm64，App／CLI 版本皆為 0.1.11。基礎包只內建 dnsmasq 2.93、Nginx 1.30.4、PHP 7.4.33／8.2.33；PHP 8.4、MariaDB 與 Node.js 維持線上選裝。本產物是未發布本機候選，未 Commit、Push、Tag、Draft 或 Publish。
- MariaDB 12.3.2 macOS ARM64 Community Runtime 已由官方 SHA-256／PGP 完整 Fingerprint 驗章後重新建置；封裝內 96 個 Mach-O 全部為 macOS 13.0 或更早、外部依賴引用為 0，資料目錄初始化、Unix Socket 啟動、`SELECT VERSION(), @@version_comment, 1 + 1`、正常停止及 Socket／PID 清理均通過。候選 Archive 為 117,744,853 bytes、1,032 個條目、單一 `12.3.2/` 根目錄，SHA-256 `85d1f44561b5becf6a802358926352ee8d1f87eefaac96e3dff64dfad932aec6`；這是隔離本機驗收候選，不是公開 Asset。Node 20 的最低系統 11.0 與 Node 24 的 13.5 亦已通過。正式 P1 尚需公開 Catalog／Assets，以及乾淨 macOS 的 Desktop 公開 Feed 外部網路下載、MariaDB 保留資料升級、Node 全域切換及失敗回復驗收。本輪未變更版本、Commit、Push、Tag、Draft 或 Publish。
- 2026-08-31：Windows x64 App 更新已改為安全退出後使用 Tauri NSIS `/UPDATE /P /R` 原地覆蓋並自動重新啟動，不走舊版移除流程；設定頁文字已同步說明 Sites、Runtime 與使用者資料會保留。
- Windows x64 App／Runtime GitHub Artifact 下載新增 8 MiB 分段、最多 4 路並行、4 次退避重試、跨 App 重啟續傳、完成後整包 SHA-256，以及設定頁速度／預估剩餘時間；macOS 下載與安裝流程保持不變。
- 本輪 Desktop 66 項、Release 規則 9 項、Updater 15 項、Vue production build、rustfmt、Updater Clippy 與 `git diff --check` 通過；Parallels Windows 11 的 x64 target Desktop 編譯及 Updater 15 項原生測試通過。公開 `v0.1.10` Windows Setup 的單 Byte Range 實測回傳 `206`、`Content-Range: bytes 0-0/49258503`。
- Windows x64 `0.1.11` 未簽章本機候選 NSIS 已完成，大小 49,295,735 bytes，SHA-256 `8c6bffb7099cfe1e8730eaa34012a973b402551e17f268d1421ab1311c5dc1c7`；PE／NSIS、File Version、Product Version、Desktop、Agent、Helper 與內建 PHP 7.4.33／8.2.33、Nginx 內容靜態檢查通過。
- Parallels Windows 11 ARM 的 x64 相容環境已由安裝版 `0.1.10` 使用 `/UPDATE /P /R` 原地更新至 `0.1.11`，Installer exit code 0 且 App 自動重新啟動。唯一 `demo.test` Site ID、Site Home、PHP 8.2、空白 Proxy、MariaDB 與 Connect 設定雜湊均保持不變；Agent 版本 `0.1.11`／Protocol 36、HTTP 200／PHP 8.2.33、Stop → Start 與 80／443 清理回歸通過。
- 2026-08-31：Windows x64 Node.js 20.20.2／24.20.0 與 MariaDB 12.3.2 已接入 Runtime Catalog v1、Agent Protocol 36 與 Desktop。Node 兩個 major 會各自顯示安裝／更新狀態，Node 20 顯示 EOL 警告；下載支援進度、取消、大小／SHA-256 與安裝前重新驗證。
- Node.js 安裝後驗證 `node.exe` 與 `npm.cmd`，但不自動切換全域或 PATH；按「設為全域」後才啟用 `node`／`npm`／`npx`／`corepack` shim。MariaDB 必須停止才能安裝或升級，成功後保留既有 data／config／log 並重新套用 PHP MariaDB 連線，失敗時恢復原 active Runtime。
- Windows Runtime 產包腳本已改為可在 macOS／Ubuntu 重跑並可只建置指定 Runtime；以本機已下載的固定上游檔案實際完成 MariaDB（約 99 MB）與 Node.js（約 36 MB）SHA-256、官方 PGP 完整 Fingerprint、單一版本根目錄及 descriptor 驗證。
- Parallels Windows 11 已用 x64 MSVC target 從目前 workspace 編譯 Agent 測試，並以真實 Node.js 20.20.2／24.20.0 Package 完成解壓、並存安裝、active 切換、動態 `node.cmd` shim 與 `node.exe`／`npm.cmd` 健康檢查；1 項原生整合測試通過。本輪 VM 編譯目錄與 Mac 驗收 Package 已清除。
- Draft Release workflow 已加入兩版 Node.js／MariaDB 的獨立 verified build job、Windows 原生真實 Archive 安裝／binary 健康檢查，以及四 Runtime Catalog 與 16 個 Release Assets 契約。`v0.1.11` Windows CI、封裝 App、Draft 與 Publish 後匿名 Feed 驗收均已完成。
- 本輪本機驗證：Desktop 64 項測試、Vue production build、Runtime 20 項與 Agent 18 項測試、Rust workspace、Release Script 8 項、workflow 與 shell syntax 均通過；另以 Windows VM 原生 x64 target 完成 Node.js 20／24 真實 Archive 驗收。
- `v0.1.11` 歷史 Stable Release：<https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.11>。16 個 Draft Assets 全數重新下載並通過總表、個別 SHA-256、Manifest 與 NSIS 完整性；Publish 後匿名 Release 頁、Stable Manifest、Runtime Catalog 與完整 Windows Setup 均為 HTTP 200，公開 Setup SHA-256 為 `3c12f1b24ffbd7675bc325b87c41f20459924a1ba14e6e3f58e9a41cbfb0c3ee`。
- Windows VM 使用 `v0.1.11` 實際 Updater 程式碼讀取公開 Stable Feed：由 `0.1.10` 判定 `0.1.11` 可更新、由 `0.1.11` 判定無新版，並以四路 8 MiB Range 下載 49,305,659 bytes Setup、完成整包 SHA-256 與 pending installer 驗證；公開 Range 實測回傳 `206`。

- `v0.1.3` 已發布為最新 Stable Release：<https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.3>。Release `379130930` 為非 Draft、非 Pre-release，共 9 個公開 Assets；遠端 annotated Tag、`main` 與 `origin/main` 均固定在 Commit `1d6625d42e16e65e2b188a5da2c4c4774f784f74`。
- 9 個 `v0.1.3` 公開 Assets 已由匿名 URL 重新下載；DMG、Windows Setup、Connect、`SHA256SUMS`、三份個別 checksum 與兩份逐位元一致的 Manifest 全數通過。公開 Stable Manifest 為 `0.1.3`、Agent Protocol 32、`requiresFullInstaller=true`，Unsigned Community 簽章欄位維持 `null`。
- Windows 11 ARM64 Parallels 的 x64 App 相容環境已從封裝版 `0.1.2` 於 App 內偵測、下載並更新至 `0.1.3`；大小與 SHA-256、Quit 後 Desktop／Agent／Nginx／PHP 清理、NSIS 覆蓋安裝及重新啟動均通過。原 `demo.test` Site ID、Site Home 與空白 Proxy 保留，更新後 HTTP 200／PHP 8.2.33。
- 完整測試：前端 55、Release Script 5、Rust 145、macOS Helper 9 項一般測試全數通過；另有 1 項需指定實際 MariaDB Runtime 與 2 項公開網路整合測試維持忽略，後兩項已在 P1 實作時分別手動執行通過。
- 隔離 HTTPS 流程已確認 CA chain、`tls-e2e.test` SAN、Nginx 1.30.4 `-t`、18444 高位 TLS 與實際 HTTPS 靜態檔回應；`demo.test` 已完成 Login Keychain 信任、HTTP 301 與正式 443 HTTPS 200 驗證。
- `pnpm lint`：TypeScript、rustfmt、Clippy 與 Swift lint 通過。
- Community Runtime Catalog 清單含 dnsmasq 2.93、Nginx 1.30.4、PHP 7.4.33、8.2.33、8.4.24 與 MariaDB 12.3.2；基礎 DMG 已依內建四個 Runtime 的規格重新打包。
- PHP 8.4.24 官方 SHA-256／PGP 驗證、CLI／FPM 設定、必要 Extension 與封裝通過；Mach-O 不依賴 `/opt/homebrew`。
- PHP 8.4.24 已透過 Agent 安裝至目前 Application Support；全域 PHP 維持 8.2.33。受管 `php.ini` 已驗證 64M 上傳限制與 Asia/Taipei，實際安裝 Binary 載入成功。
- DMG 唯讀掛載後，內外層 SHA-256、App 簽章與內建 Runtime Descriptor 雜湊全數通過；App 內只有 dnsmasq、Nginx、PHP 7.4／8.2，沒有 `-dev`、PHP 8.4 或 MariaDB Runtime。
- GitHub Actions Windows MSVC 完整檢查與 NSIS 建置成功；產物為 45 MiB 的單一自解壓安裝程式。
- MariaDB 12.3.2 Runtime 官方 SHA-256／PGP 驗證、Server／Client 版本與封裝通過；隔離流程 Start → TCP SQL → Stop → Start → 資料讀回通過。
- MariaDB 首次初始化已用實際 `Application Support` Runtime 與含空白的隔離資料路徑驗證；12.3.2 TCP SQL 查詢通過。
- Agent 重啟後會由 fabDev 專用 PID 與 Unix Socket 恢復 MariaDB 運行狀態，仍可從主控台單獨停止；失效 PID 不會被接管。
- App 啟動時會依 `state/mariadb.json` 恢復 MariaDB 最後一次成功啟動／停止的狀態，並與 Web stack 自動啟動設定分離。
- 左側 MariaDB 頁面可獨立啟停並持久設定非特權 TCP Port 與 Data Directory；運行中、非絕對路徑及非 MariaDB 的非空目錄會被拒絕。
- MariaDB 連線來源完全自動：Managed Service 實際運行時使用 fabDev Socket，未安裝或已安裝但停止時使用 System／Homebrew 連線；啟動或停止後立即重建使用中的 PHP-FPM 設定。Unix 依 Socket、Windows 依 fabDev PID 與 TCP readiness 判定 Managed 狀態。左側 MariaDB 頁面不顯示來源或 Socket 選項，未安裝時也不顯示設定卡片；已以 Adminer 驗證 `localhost` 登入 Homebrew MariaDB。
- 左側 MariaDB 頁面新增 macOS `my.cnf`／Windows `my.ini` 額外選項編輯器及 root 密碼設定；額外設定會由 MariaDB 驗證，受管連線與程序選項不能覆寫，密碼不持久化。
- 主控台安裝／移除隔離流程通過：執行中拒絕移除，停止後只移除 Runtime，重裝後可讀回保留資料。
- `fabdev-share` 雙向 TCP 轉送及停止後 Port 釋放測試通過；`fabdev-connect` 的 hosts 新增／移除、衝突拒絕、網域驗證、雙向轉送與 Port 釋放共 4 項測試通過。
- `fabdev-connect` 通過 `x86_64-pc-windows-msvc` 交叉編譯檢查；Windows GUI、UAC、實際 hosts 與瀏覽器流程待 Parallels Windows 11 驗收。
- Node.js 24.19.0 LTS 官方 macOS ARM64 Archive SHA-256 與發布者 PGP 簽章驗證通過；選裝套件已產生並確認 Node v24.19.0、npm 11.17.0、描述檔與單一 `24.19.0/` 封裝根目錄。
- Proxy 聚焦測試確認自訂新增／移除與驗證、設定持久化、HTTP Host 改寫、Credential CORS、實際 streaming response、單一 Port 衝突隔離及停止後 Port 釋放。

## 2026-09-05 工作日誌

- 依 Repository Owner「穩定、保持現在功能、不擴充」要求完成重點路徑查驗，共記錄並修正 20 項可重現問題。範圍包含 LAN Share 每次 HTTP 請求白名單及停止清理、Site document root 與錯誤回復鎖、Runtime 停滯下載取消／任務生命週期／套件身分／安裝互斥／回滾、MariaDB 更新回復順序、版本切換 symlink、終端整合寫入順序、Proxy 任務回收／重試／SQLite 交易，以及 Desktop 輪詢與 busy 競態。完整重現、修正及限制見 [`STABILITY_CODE_AUDIT_2026-09-05.md`](STABILITY_CODE_AUDIT_2026-09-05.md)。
- UI 只整理既有資訊與排版：Agent 狀態移到設定下方；總覽明確標示 Web 服務控制範圍；MariaDB 顯示自動連線來源；PHP、Node.js、MariaDB Runtime 卡片改為緊湊一致，PHP 只顯示使用中的 Site 數量；Proxy 頂部將資料操作與服務操作分組。依 Repository Owner 後續確認，Sites 與 Proxy 既有清單排版保持不變，後續不再自行調整 UI。
- 最後完整驗證通過 Desktop 88、Release 規則 18、Rust 281、macOS Helper 9 項測試，7 項需外部環境的 Rust 測試維持 ignored；`pnpm lint`、rustfmt、Clippy、TypeScript typecheck 與 `git diff --check` 通過。隔離 Vite 預覽確認總覽、Sites、PHP、Proxy、設定的渲染與導覽；原生 Tauri 視窗因已有同識別碼 App 正在執行，未列為實機驗收。
- 查驗完成時沒有變更 App `0.1.22`／Agent Protocol `38`，也沒有重打 Runtime、進版、Tag、Draft 或 Publish；原本未追蹤的 `note.txt` 保持原狀。後續依 Repository Owner 明確指示，以 Commit `75e09cc` 提交並推送全部修正。
- 推送後由既有 push trigger 自動執行 Windows x64 Run [`33955789378`](https://github.com/JimmyWon1028/fabdev/actions/runs/33955789378)，MSVC、前端測試、Windows 發布契約、Rust workspace、fabDev Connect、Unsigned NSIS 與兩個 Artifact 上傳皆成功。此結果不等同 Windows 實機啟動，也沒有建立 Draft 或 Release。

## 2026-08-30 工作日誌

- `0.1.2` 封裝版 App 更新驗收在 macOS 發現大小寫不敏感磁碟會把新舊 App 名稱誤判為兩份 App；已於 `0.1.3` 修正同 inode 路徑辨識，同名但確實為不同 App 時仍會安全拒絕更新。
- `v0.1.3` GitHub Actions 已完成 macOS ARM64、Windows x64 與 Draft Release Jobs。Draft 內 9 個 Assets 已重新下載並通過大小、SHA-256、Manifest、DMG 內部 checksum 與公開內容邊界驗證。
- macOS ARM64 已完成 `0.1.1 → 0.1.3` 覆蓋更新、資料保留、`demo.test` DNS／HTTP 200、PHP 8.2.33 與安全 Quit 清理；Windows 已完成 `0.1.1 → 0.1.3` 人工覆蓋、解除安裝資料保留與重新安裝生命週期驗收。
- Repository Owner 明確核准後，`v0.1.3` 已於 `2026-08-30T00:54:23Z` Publish。發布後 9 個 Assets、公開 Stable／App Manifest、匿名下載與 checksum 均再次驗證通過。
- Windows 封裝版 `0.1.2 → 0.1.3` App 內線上更新已完成：App 下載 48,728,655 bytes Setup、驗證 SHA-256 `fdb9fe3830791be471311f701d7ba1c4e8877e4ae3d7fa3a3e7b03b66aec4254`，安全 Quit 後開啟 NSIS；更新後 Desktop／Agent 皆為 `0.1.3`、Protocol 32，唯一 Site、Site Home 與空白 Proxy 均保留。
- 驗收期間觀察到 Windows Agent 會重複記錄 PHP 8.2 狀態端點 `404 Not Found`，主控台也持續等待 PHP-FPM 指標；實際 `demo.test` HTTP 200 與 PHP 8.2.33 正常，因此不阻擋 `v0.1.3`，但列入後續修正。
- P2 Runtime Catalog v1 規格已完成；第一個目標為 PHP 8.4.24 macOS ARM64／Windows x64 Side-by-side 線上安裝，採固定 GitHub Release URL、`.part`、大小／SHA-256、使用者確認、Agent 固定健康檢查與失敗清理。Unsigned Community 的 Catalog／Package signature 固定為 `null`，完整契約見 [`RUNTIME_ONLINE_UPDATE_SPEC.md`](RUNTIME_ONLINE_UPDATE_SPEC.md)。
- P2.1 已完成 Runtime Catalog v1 Typed Model、1 MiB Parser、產生器與嚴格 Validator；涵蓋固定 Product／Channel、RFC 3339 UTC 時間、SemVer／Protocol 相容、Sequence 與 Catalog SHA-256 防回退、兩平台 PHP 8.4.24 固定 URL／檔名、nullable signature、上游來源驗證、大小／SHA-256 及重複項目檢查，並維持既有本機 Runtime descriptor 相容。
- P2.2 已完成 Agent Protocol 33 Runtime 更新請求／回應、固定 Catalog URL、GitHub HTTPS Redirect Host 白名單、系統 Proxy／信任庫、Catalog 與 Sequence 快取、`.part` 串流大小／SHA-256、原子完成、驗證快取重用、背景進度輪詢、取消／失敗清理、啟動殘檔清理及 Shutdown 取消。公開 Runtime Feed 尚未發布，GitHub 匿名實際下載留待 P2.4。
- P2.3 已完成 PHP Runtime 線上安裝 UI、Unsigned Community 警告、版本／大小／SHA-256／進度顯示、下載與安裝兩次確認，以及 Protocol 33 `InstallDownloadedRuntime`。Agent 安裝前會重新驗證快取 Catalog 與 Package，解壓至 staging 後執行固定 CLI／版本檢查，安裝後再驗證必要 MySQL extensions 與 macOS FPM／Windows CGI；PHP 8.4.24 只並存安裝，不切換 `current`、全域 PHP 或 Site，失敗時清除本次新增內容。公開 Feed、真實兩平台 binary 與 Site HTTP 驗收留待 P2.4。
- P2.4 執行規劃已建立於 [`P2_4_RUNTIME_DRAFT_ACCEPTANCE_PLAN.md`](P2_4_RUNTIME_DRAFT_ACCEPTANCE_PLAN.md)：正式 Community Runtime 產生器、Windows 空白 php.ini／必要 extensions 回歸及 Draft workflow 的 14 個 Asset 契約已完成，正式候選版為 `0.1.6`。
- P2.4a 已實作正式 Rust Runtime Catalog v1 產生器、固定兩平台 PHP 8.4.24 Package metadata、Windows 專用可重現 Package 腳本、空白使用者 php.ini／內部必要 MySQL extensions 分離，以及包含 14 個 Assets 且永不自動 Publish 的 Draft workflow；本機 Release Script 7 項與靜態檢查通過，Windows MSVC Run `33293398434` 的格式、前端測試、Rust workspace、Connect、NSIS 及產物上傳也全數通過。
- `v0.1.4` 首次重新打包的 Windows Job 與三個 macOS Runtime 建置通過，但完整 Rust 測試發現 Windows Runtime `minimumOsVersion: "11"` 不符合兩段數字契約；Draft 未建立，遠端 Tag 保留且不移動。修正為 `"11.0"` 後，Root／Desktop package、Tauri config、Cargo workspace 與全部 fabDev workspace lock entries 已升為 `0.1.5`。
- `v0.1.5` Draft workflow Run `33295048040` 全數通過並建立 14 個 Assets；重新下載後的總表、個別 checksum、App／Runtime Manifest、DMG、NSIS、Connect 與兩平台 PHP 8.4.24 Archive 均通過靜態驗證。macOS `0.1.3 → 0.1.5` 覆蓋安裝保留唯一 `demo.test`，HTTP 200；Production Agent 隔離安裝 PHP 8.4.24 後 CLI、FPM、`mysqli`、`pdo_mysql` 正常，且未切換全域 PHP、Site 或 `current`。
- Windows `0.1.3 → 0.1.5` 覆蓋安裝已通過：Protocol 33、唯一 `demo.test`、全域 PHP 8.2.33、空白 Proxy 與 MariaDB 未安裝狀態均保留，HTTP 200。PHP 8.4.24 Package 的大小／SHA-256 驗證成功，但 Rust `tar` 完成 79 個檔案與 7 個子目錄解壓後，在套用 Windows 目錄 mtime 時回傳 `Access is denied (os error 5)`；失敗 staging、Catalog 快取與暫存檔已精確清除，既有服務與 PHP 8.2.33 仍正常。
- Windows Runtime 修正為解壓時不保留 Archive mtime，並在 Draft workflow 使用當次真實 `php-8.4.24-windows-x64-community.tar.gz` 執行 Rust 安裝回歸；本機 Rust workspace、Release tests、Clippy、格式與 diff 檢查通過。`v0.1.5` 不發布，需升版、Windows CI 真實 Package 安裝與兩平台重新驗收後才能 Publish。
- 未標記候選 Commit `1d16676` 已通過 Windows x64 CI Run `33300616719`：格式、前端測試、Desktop sidecars、內建 Windows Runtime、完整 Rust workspace、Connect、NSIS 與產物上傳全數成功；專案版本因此升為 `0.1.6`，真實 PHP 8.4.24 Package 安裝回歸留在 Draft workflow 執行。

## 2026-08-29 工作日誌

- 專案正式版本來源已由 `0.1.1` 更新為 `0.1.2` 本機候選版；本次已取得重新打包授權，但不包含 Commit、Push、Tag、Draft Release 或 Publish 授權。
- 本機 `fabDev-Community-0.1.2-macos-arm64.dmg` 已重新打包完成，大小為 98,639,468 bytes，SHA-256 為 `4b718f1f639347e93531ea192c5064883620f9fd09f509f0185fb0df2a754c2b`。Disk Image checksum、27 個內層 SHA-256、App／Build `0.1.2`、ad-hoc 簽章、ARM64 Desktop／Agent／CLI、固定四個內建 Runtime、安裝／移除程序來源一致性與公開內容邊界均通過。
- P1 App 更新已接上 Desktop 設定頁與 `crates/updater`：支援啟動後每日自動檢查、手動檢查、Stable 新版資訊、Release Notes、下載進度、完整 DMG／Setup.exe 下載、大小／SHA-256 驗證，以及走安全 Quit 後開啟已驗證安裝包。第一階段不做背景自動覆蓋安裝。
- 更新來源固定為 Public GitHub Releases Stable Manifest；Manifest 會嚴格驗證產品、Channel、版本、發布時間、官方 URL、平台、架構、完整安裝模式、檔名、大小與 SHA-256。Unsigned Community 要求 `signature: null`，網路使用平台原生 TLS、系統 Proxy 與系統信任庫。
- 實際公開 Stable Manifest 檢查通過；並以相同下載流程完整取得 99,295,774 bytes 的 macOS DMG，通過大小、SHA-256、待安裝 Manifest 快取與再次驗證後清除測試檔。前端 55 項、Updater 5 項一般測試與完整 `pnpm test`／`pnpm lint` 均通過；另有 2 項明確標記的公開網路整合測試維持忽略，已在本次分別手動執行通過。
- `v0.1.1` 已發布為最新 Stable Release：<https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.1>。Release `378823889` 狀態為非 Draft、非 Pre-release，共 9 個 Assets；未登入 Release 頁面回傳 HTTP 200。9 個 Assets 已從公開 URL 全部重新下載，大小、總表與個別 SHA-256、兩份 Manifest 及與發布前 Draft 的逐位元比對全數通過；遠端 annotated Tag 仍固定在 Commit `8d70808`。
- Repository Owner 已明確授權提交並推送發布前後驗收文件、更新 `v0.1.1` Release Notes、Publish 與公開下載驗證。
- `v0.1.1` Windows x64 Setup 已在 Parallels Windows 11 ARM 的 x64 模擬層完成 `0.1.0 → 0.1.1` 覆蓋更新、資料保留、Start／Stop／Start、PHP 7.4／8.2 切換、HTTP 200、解除安裝與乾淨資料基線首次安裝。首次啟動只有 `demo.test`，Proxy 為空；解除安裝清除 App、登錄、Hosts、程序與 Port，並依政策保留使用者資料。
- Draft Connect 已確認 Shared Folder 啟動後轉存相同 SHA-256 的本機 Runtime 並進入 UAC `--elevated`；同時驗證它會拒絕接管本機 fabDev 已存在的同名 Hosts 紀錄。多 Site 實際轉送與中斷清理維持 P2，不列為 P0 NSIS Publish 阻擋條件。
- quarantine DMG 副本保持原 SHA-256，Gatekeeper 對 ad-hoc、無 Team ID 的 App 如預期回報 rejected；管理員安裝已在完整生命週期驗收通過。53／80／443 檢查位於 Helper 寫入前，實際特權 Port 衝突因 sudo 授權已失效未再次重跑。
- macOS hosted release 的 `rust-objcopy` 警告來自 runner Rust 工具缺少 `libLLVM.dylib`；已讓 Tauri release build 與 Community CLI 明確使用 `CARGO_PROFILE_RELEASE_STRIP=none`。完整測試、lint 與無 stripping 警告的 release App build 通過，修正已推送至 main，但不移動固定的 `v0.1.1` Tag 或變更 Draft Assets。
- 專案正式版本來源已由 `0.1.0` 更新為 `0.1.1`；annotated `v0.1.1` Tag 固定在 Release Commit `8d70808`。GitHub Actions 已從該 Tag 重新建置 macOS ARM64／Windows x64 產物並建立 Draft，完成驗收後已另行 Publish。
- 本機重新打包的 `fabDev-Community-0.1.1-macos-arm64.dmg` 為 98,158,623 bytes，SHA-256 為 `fba390ef39b0fe6e0542a64448c4af954423bc2ea8a3e3ca47777397565a22fc`；DMG、27 個內層檔案、App／Build 版本、ad-hoc 簽章與 Desktop／Agent／CLI ARM64 均驗證通過，新版 Uninstaller 與來源一致。此 Hash 只記錄本機候選包，不取代未來 Draft Assets 的重新下載驗證。
- `v0.1.1` Draft 的 9 個 Assets 已全部重新下載；總表與三份個別 SHA-256、兩份逐位元一致的 Manifest、實際檔案大小及 DMG 內部 27 個校驗項目全數通過。DMG 為 99,295,774 bytes、SHA-256 `24849fd966de2f61c4641056f9ab1c6b0b0ed59308f2e9b3cb6388cdf60ddb28`；Windows Setup 為 48,332,278 bytes、SHA-256 `5bd0c91c8885e855c03865aba9909b02c26ee2e73503450c1af27fa3fd310319`；Connect 為 749,568 bytes、SHA-256 `2082d724e809a04111a78a74fe7f0aadd021218569a4589a8c6b7b9fd0a4710f`。
- 從 `v0.1.1` Draft 重新下載的 DMG 已在恢復至 fabDev 未安裝基線的 Mac 完成管理員首次安裝；App／Helper 正確安裝，首次初始化只有 `demo.test`、Proxy 清單為空，Site Home 已保存為 Demo 父目錄，重啟後沒有掃描其他本機專案。外部 Resolver 與 System／Homebrew MariaDB 全程保持不變。
- macOS App 選單的 `Quit fabDev` 已以實際 UI 操作驗證，Desktop、Agent、dnsmasq、Nginx、PHP-FPM、Proxy 與內部 Port 全部清理。`demo.test` 啟用 HTTPS 後，Login Keychain CA 信任、HTTP 301、HTTPS 200、leaf SAN 與私鑰 600 權限均通過。
- 同版覆蓋更新保留 Site ID、Site Home、HTTPS、CA／leaf certificate、Demo、空白 Proxy 與 Resolver；更新後手動開啟 App 可正常恢復服務。完整移除則清除 App、Helper、使用者資料、Demo、CA、程序與 listener，三個本次項目移至垃圾桶且可復原，外部 Resolver 與 MariaDB 仍未受影響。
- 從 GitHub Draft 重新下載的 `v0.1.0` DMG 已通過管理員安裝、Helper／Resolver 建立、唯一 `demo.test` 的 DNS、HTTP、HTTPS、憑證 SAN 與 Login Keychain 信任驗證；Proxy 首次安裝清單為空。
- 乾淨初始化發現 Site Home 未持久化，導致預設掃描其他本機專案；已改為建立 `demo.test` 後同步保存其父目錄，並加入不匯入同層無關資料夾的回歸測試。
- macOS App 選單的原生 Quit 項目會直接結束 Desktop，沒有停止 Agent 與 Web 服務；已換成具有 `Command+Q` 的 fabDev 自訂 Quit 項目，統一交由既有的安全退出流程處理。
- Community 移除程序原本只依目前資料目錄的 CA Fingerprint 撤銷信任，無法清除舊資料留下的 fabDev CA；已改為逐張核對精確 Subject、Issuer 及 Fingerprint，再移除所有符合的 fabDev 自簽 CA，且不依賴使用者資料仍存在。
- `v0.1.0` 原始移除程序已清除 App、Helper、資料與 Demo；殘留的舊 fabDev CA 已依精確 Fingerprint 人工移除，安裝前保留的外部 `/etc/resolver/test` 也已恢復。這項人工補救不算原始安裝包通過移除驗收。
- 以上三項為 `v0.1.0` Draft 的 P0 阻擋問題；原 Tag 與 Draft 保持不變且不得 Publish。修正需使用新的 Patch 版本重新打包、建立 Draft 並重跑完整驗收。

## 2026-08-26 工作日誌

- 完成 Agent Protocol 25 Proxy Manager；新增獨立 `fabdev-proxy` Rust Runtime、新增／編輯／移除、Credentials Origin、全部／單獨啟動停止、CLI、Desktop 頁面與 SQLite 設定及啟動狀態持久化。
- 隔離 Agent 流程確認自訂 Proxy 新增後可跨重啟保存；執行中的 Connection 移除時會停止並釋放 Port，第二次重啟後不會恢復已移除設定。
- Proxy Listener 固定 loopback，其他程序占用 Port 時只標記該 Connection Failed；上游請求或 15 秒 TCP Health Check 失敗標記 Degraded，不影響其他連線。
- 完成單一穩定 Node.js LTS Runtime 的狀態、安裝與移除；既有 SQLite `node_version` 欄位保留供舊資料相容，但不再由 Site 使用。
- 新增左側倒數第二項 Node.js 頁面；預設顯示未安裝，安裝後可由同一頁獨立移除。
- 建立 Node.js 官方 Archive／SHA-256／PGP 驗證與 fabDev Runtime 封裝腳本；Runtime 不修改 Homebrew、nvm、Herd、系統 Node.js 或使用者 PATH。
- 使用隔離 Agent 與實際選裝套件完成預設未安裝 → 安裝 → Node v24.19.0／npm 11.17.0 執行 → 移除 → 回到未安裝的完整流程。
- 完整前端、Rust workspace、macOS Helper 測試與 lint 通過；macOS 缺少 Windows MSVC C Header／Library 工具鏈，因此本機 Windows workspace 交叉檢查未完成，仍以 GitHub Actions Windows MSVC 為正式驗證環境。

## 2026-08-25 工作日誌

- 完成 Agent Protocol 20 的每 Site HTTPS 流程、本機 CA、`.test` SAN leaf certificate、Nginx 8443 TLS listener、HTTP 轉址及 System Helper 固定 `443→8443` 代理。
- 處理已安裝舊版 Helper 未包含 HTTPS 入口的狀況；更新並重新安裝 Helper 後，同意信任目前使用者 Login Keychain 內的 fabDev CA，再重新啟用 `demo.test` HTTPS。
- 最終以 `demo.test` 驗證 DNS、HTTP 301、正式 443 HTTPS 200、憑證 SAN 與 CA chain；先前瀏覽器的 `ERR_SSL_UNRECOGNIZED_NAME_ALERT` 已排除。
- 查閱 Laravel Herd 官方 AI／MCP 功能：Herd 讓外部 AI Client 透過 MCP 取得 Site／Runtime／Service 資訊，執行 Site 診斷、HTTPS／PHP 切換及服務管理；它不是內建生成式 AI 對話功能。
- fabDev 後續 MCP 方向定為既有 Agent Protocol 的薄型轉接層。第一階段優先提供唯讀的 `site_information`、`site_status`、`diagnose_site` 與 Log／服務狀態，再逐步開放需確認的 HTTPS、PHP 與服務啟停操作；不得提供任意 Shell 或擴大 Helper 權限。

## 驗證邊界

- 目前公開 Stable Manifest 為 `0.1.35`，只列 Windows x64 與 macOS ARM64 兩個安裝包。
- 歷次實機驗收中，Windows 已完成封裝版 App 內 `0.1.2 → 0.1.3`、`0.1.11 → 0.1.12` 更新驗收、0.1.12 舊 launcher 失敗重現與 0.1.14 手動覆蓋驗收、0.1.15 VC Runtime prerequisite 與 Proxy 連線 VM 驗收、0.1.17 Managed MariaDB 刪除／半成品復原實機 Gate、0.1.20 安裝語言／單一實例／版本 Gate，以及 `0.1.25`、`0.1.26`、`0.1.27` Repository Owner 實機 Gate；0.1.14 新 launcher 發起後續版本更新與下載中途取消尚未執行完整 VM UI 補測。macOS 已完成 `0.1.1 → 0.1.3` 與 `0.1.3 → 0.1.12` 覆蓋更新；`0.1.25`、`0.1.26`、`0.1.27` 因安裝程序未變，依既定規則只做重新打包、映像與封裝內容驗證，不重跑人工生命週期測試。
- 更新失敗與重試由 Updater 聚焦測試覆蓋；公開 Release 的成功下載與覆蓋流程已實測，但不會為了製造故障而修改已發布 Asset 或 Stable Manifest。
- `fabdev-updater` 已通過 `x86_64-pc-windows-msvc` 交叉編譯；完整 Desktop 的 Windows 本機交叉檢查停在既有 bundled SQLite C 建置缺少 MSVC `stdlib.h`，需由 Windows MSVC GitHub Actions 或實機環境驗證，並非 Updater Rust 程式錯誤。
- `v0.1.0` 的首次 Site Home、App 選單 Quit 與舊 CA 清理三項阻擋問題，已由 `v0.1.1` Draft 在恢復至 fabDev 未安裝基線的 Mac 完成首次安裝、覆蓋更新與完整移除回歸。
- 覆蓋安裝程序結束後未觀察到 App 保持運行；手動開啟後所有服務與保留資料驗證通過。若後續要把「更新後自動重新開啟 App」列為發佈條件，仍需在另一個 macOS Session 重現確認。
- Gatekeeper quarantine 已驗證會拒絕 ad-hoc App；53／80／443 衝突腳本已確認先檢查再寫入，但本次未在 sudo 授權失效後重新建立實際特權 Port 衝突。
- release stripping 工具鏈警告已在 main 修正並以無警告 release App build 驗證；固定的 `v0.1.1` Tag 與既有 Draft Assets 不回寫此未來建置修正。
- Windows x64 Setup 已在 Parallels Windows 11 ARM 的 x64 模擬層完成生命週期驗收；乾淨實體 Windows x64、SmartScreen 簽章信譽與 IIS／Herd 共存尚未驗證。

## Stable 後續 Roadmap

以下項目屬於維護、下一階段功能或長期產品化驗收，不阻擋 `v0.1.22` Community Stable 基線。Laravel Herd 可借鏡但尚未完成的完整盤點與優先順序，見 [`HERD_REFERENCE_BACKLOG.md`](HERD_REFERENCE_BACKLOG.md)。

### 已完成：Community 發布基線

- [x] 完成 Public Repository、Release Asset 命名、Stable Channel、App Manifest v1、Draft／Publish 與回復契約；見 [`PUBLIC_RELEASE_SPEC.md`](PUBLIC_RELEASE_SPEC.md)。
- [x] 建立 Release Asset／Manifest／Checksum 產生器；驗證四個版本來源與 Agent Protocol，不覆蓋既有輸出，也不執行打包或發布。
- [x] 建立只接受手動雙重確認、既有 Tag 且只會建立 Draft 的 GitHub Actions Release workflow；只有最後 Job 具寫入權限，已用 `v0.1.0` 與 `v0.1.1` 完成兩平台建置與 Draft 建立。
- [x] 在恢復至 fabDev 未安裝基線的 Mac 驗證安裝 → 自動啟動 → `demo.test` → 更新 → 完整移除；`v0.1.1` 已通過原三項阻擋問題回歸與外部 Resolver／MariaDB 共存檢查。
- [x] 驗證 Gatekeeper、quarantine 與管理員授權；實際 53／80／443 特權 Port 衝突保留為後續補充驗收。
- [x] 修正 release stripping 工具鏈警告。
- [x] 建立第一個 `v0.1.0` Draft Release，重新下載 9 個 Assets，核對實際大小、Manifest 與 SHA-256；目前仍未 Publish。
- [x] 建立 `v0.1.1` Draft Release，重新下載 9 個 Assets 並驗證大小、Manifest、SHA-256、DMG 內容與公開內容邊界；完成 macOS／Windows 驗收後已 Publish。
- [x] Repository Owner 已在 Mac／Windows 驗收完成後人工核准 `v0.1.1` Publish。
- [x] 更新 `v0.1.1` Release Notes、Publish Stable Release，並完成未登入頁面、9 個公開 Assets、Checksum、Manifest、Draft 位元組與固定 Tag 驗證。
- [x] 建立並驗證 `v0.1.3` Draft Release；完成 macOS／Windows 覆蓋、Windows App 內線上更新、資料保留及 Publish 後公開下載驗收。
- [x] Repository Owner 已核准 `v0.1.3` Publish；Release Notes 已補上發布後驗收結果，Stable Tag 固定在 Commit `1d6625d`。
- [x] `v0.1.20` 已完成 Windows x64／macOS ARM64 30 個 Assets、Manifest、Runtime Catalog、Checksum、兩平台 Gate 與 Stable Publish，並由公開 Latest URL 提供 App Manifest 與 Runtime Catalog。
- [x] `v0.1.21` 已完成 App-only Release 與 Runtime Distribution 分離；App Release 保留 9 個跨平台 App Assets，選裝 Runtime 由獨立 `fabdev-runtimes` 的 `catalog-v4` 提供，兩者不共用版號或發布週期。

### 維護與下一階段功能

- [x] 2026-09-20 Repository Owner 明確要求開始下一版進版打包，依固定 Windows-first Gate 先建立 Windows x64 候選。四個正式版本來源與 13 個 Cargo workspace lock entries 已進版為 `0.1.26`，Agent Protocol 維持 `40`；本機完整 `pnpm test` 通過 Desktop 100、Release 規則 20、Rust 298、macOS Helper 9 項測試，另有 7 項外部環境測試依設計 ignored，`pnpm lint`、`pnpm build` 與 `git diff --check` 通過。候選 Commit `a42cf03b28388dc28eeea327ea3214112ffc4b4e` 已推送；Windows x64 Run [`35475685656`](https://github.com/JimmyWon1028/fabdev/actions/runs/35475685656) 於 2026-09-20 07:16:58～07:23:36（Asia/Taipei，UTC+8）完成，格式、前端測試、Release 契約、Desktop sidecars、Bundled Windows Runtimes、PHP FastCGI worker pool、MSVC workspace、fabDev Connect、Unsigned NSIS 與兩個 Artifact 上傳全數成功。Artifact `fabDev-Community-Windows-x64` ID `10593368951`、ZIP 49,522,470 bytes、SHA-256 `52410610f1bc44b6ad7c6da227956b17febcd61b84c8612b39fb140c0efeb0dc`；`fabDev-Connect-Windows-x64` ID `10593643681`、ZIP 332,543 bytes、SHA-256 `5c628da114510ef5aa6ecb9aa7f82488f01331b59b7e46b0c3eb87c41fefeb56`，均保留至 2026-12-19 07:16:58（Asia/Taipei，UTC+8）。CI 成功只完成候選建置，不等同 Windows 實機啟動驗收；CI 完成時停在 Repository Owner 實機 Gate。此階段不包含 macOS 打包、線上 Runtime Package、Tag、Draft 或 Stable Publish。
- [x] 2026-09-20 Repository Owner 已明確回報上述 Windows `0.1.26` 候選實機 Gate 通過，並指示依固定協議繼續下一 Gate。授權範圍為提交及推送 Gate 紀錄、建立並推送固定於 Gate 紀錄 Commit 的 annotated Tag `v0.1.26`、重新打包 Windows x64，以及建立 Windows-first Draft；不包含 Stable Publish、macOS 打包或線上 Runtime Package／Catalog。
- [x] 2026-09-20 Windows-first Draft Gate 已完成。Gate 紀錄 Commit `76d6c2d50561d29fcc95e00e27c17187731b757a` 已推送；annotated Tag `v0.1.26` 的 Tag Object 為 `f9684c288b3a36afa53543a7e30b4ec06c6fe71a`，固定指向該 Commit。Draft workflow [Run `35476309050`](https://github.com/JimmyWon1028/fabdev/actions/runs/35476309050) 於 2026-09-20 07:30:32～07:44:03（Asia/Taipei，UTC+8）完成，Request、Windows x64 重打包與 Draft Jobs 全數成功，macOS Job 依指定 skipped。Release ID `392254189` 維持 `draft=true`、`prerelease=false`、`published_at=null`，固定 Manifest `publishedAt=2026-09-19T23:30:18Z`；共 7 個 App-only Assets、50,294,751 bytes，未含 macOS、線上 Runtime Package 或 Catalog。Windows Setup 為 49,542,815 bytes、SHA-256 `3d15ddbd9475cdd30758f01de33b54e02d212aa0888110a834dbf2acb59f5303`；Connect 為 749,568 bytes、SHA-256 `fed39c5930c32ed6ca48b4e9a6308553952ad43eb86648b4d119d578d1fff8dd`；App／Stable Manifest SHA-256 均為 `ee3e38743de6e31a821327d083836255353f58065a8a6f82fbc7bc42a7ca00da`。全部 Draft Assets 已重新下載；Setup 初次下載因連線中斷只有 3,078,622 bytes，單檔完整重抓後，GitHub digest、大小、`SHA256SUMS`、兩份個別 checksum、Manifest 平台邊界與 App-only 邊界全數通過。Release Notes 已完成，更新後重新確認 Release 綁定 `v0.1.26`、Tag 未移動、7 個 Asset ID／大小／digest 均未改變；Draft Gate 完成時唯一未完成的 checklist 是 Repository Owner 明確 Publish 授權，公開 Latest 當時仍為 `v0.1.25`。
- [x] 2026-09-20 Repository Owner 已明確核准 `v0.1.26` Windows-first Stable Publish。Release ID `392254189` 於 2026-09-20 09:02:07（Asia/Taipei，UTC+8）發布為 `draft=false`、`prerelease=false`，並成為 Latest Stable。發布後全部 7 個 Assets 已由未登入公開 URL 重新下載，Asset ID、大小、GitHub digest、`SHA256SUMS`、兩份個別 checksum、App／Stable Manifest 與 Draft 驗收檔逐位元一致；公開 Release 頁與 Latest Stable Manifest 均回傳 HTTP 200。Setup、Connect 與 Manifest SHA-256 分別維持 `3d15ddbd9475cdd30758f01de33b54e02d212aa0888110a834dbf2acb59f5303`、`fed39c5930c32ed6ca48b4e9a6308553952ad43eb86648b4d119d578d1fff8dd`、`ee3e38743de6e31a821327d083836255353f58065a8a6f82fbc7bc42a7ca00da`；遠端 Tag Object `f9684c288b3a36afa53543a7e30b4ec06c6fe71a` 與 peeled Commit `76d6c2d50561d29fcc95e00e27c17187731b757a` 未移動，目前沒有殘留 Draft Release。Latest Manifest 只包含 Windows x64 Installer；macOS ARM64 尚未補入，未包含線上 Runtime Package 或 Catalog。
- [x] 2026-09-20 Repository Owner 明確要求補齊 `v0.1.26` macOS ARM64，並授權重新打包及發布至既有 Release。建置使用隔離 detached worktree 與固定 Annotated Tag Commit `76d6c2d50561d29fcc95e00e27c17187731b757a`，未修改程式碼、共用設定、版本或 Tag；macOS bundled Runtime manifest、descriptor 與封裝腳本相較 `v0.1.25` 未變，四個 Runtime Archive 亦與公開 `v0.1.25` DMG 包內內容逐位元一致。完整驗證通過 Desktop 100、Release 規則 20、Rust 298、macOS Helper 9，另有 7 項外部環境測試維持 ignored；`pnpm lint`、rustfmt、Clippy、Swift lint 與 `git diff --check` 通過。DMG 為 100,053,655 bytes，SHA-256 `16218fb8309b35767714222332314f57e8d3934b9933438e287ef8a8b9572ef2`；`hdiutil verify`、內外 checksum、App／CLI 0.1.26、ad-hoc codesign、Desktop／Agent／CLI／Helper ARM64、Runtime descriptor、Archive 一致性與無 Homebrew 執行期依賴均通過。補版只新增 DMG 與個別 checksum，並替換 `SHA256SUMS`、App／Stable Manifest 及 Release Notes；Windows Setup、Connect 與兩份 Windows 個別 checksum 的 Asset ID、大小、digest 皆未改變，Release ID、Tag、Commit、發布時間與 Manifest `publishedAt=2026-09-19T23:30:18Z` 亦保持不變。最終 9 個 App-only Assets 共 150,349,524 bytes，已由未登入公開 URL 全部重新下載並與發布集合逐位元一致；GitHub size／digest、總表、三份個別 checksum、兩份逐位元一致 Manifest、Latest Manifest、Release HTTP 200 與兩平台 Installer Range HTTP 206 均通過，未包含線上 Runtime Catalog、Package 或 Archive，目前沒有殘留 Draft Release。
- [x] `0.1.26` Windows 候選已納入背景啟動與 Quit 行為：設定新增「啟動時顯示主控面板」，預設關閉；Desktop 啟動時先維持隱藏及 macOS Accessory activation policy，但仍照常自動啟動服務。從背景 Quit 時不再先顯示主視窗或 Dock 圖示，只有停止服務或開啟更新安裝程式失敗時才恢復主視窗與錯誤。此修改未改動 Agent Protocol 或服務啟動順序。
- [x] `0.1.26` Windows 候選已納入 Desktop 與服務狀態修正：一般頁面左右留白縮減為原本一半；Sites／Proxy 名稱欄依可用寬度增加；新增／編輯 Site 關閉 WebView 首字母自動大寫。Dashboard 會把已安裝但未運行的必要服務顯示為停止，若其他 Web 服務正在運行但 Nginx 未運行則顯示失敗；macOS 受管程序辨識新增 `nginx: master process` 前綴，避免 Stop／Quit 漏掉 Nginx master。
- [x] `0.1.26` Windows 候選已納入封裝與開發環境契約：macOS Desktop 與 dev Agent 宣告 Local Network 使用原因，dev Agent 以 ad-hoc signed App bundle 啟動；Windows 內建 PHP Manifest 保存 Catalog Package SHA-256 與 sequence，只替缺少 receipt 的既有 bundled Runtime 補寫且不覆蓋線上安裝 receipt。Windows 動態 PHP FastCGI Worker 的後續方向另記於 `docs/WINDOWS_DYNAMIC_PHP_FASTCGI_WORKERS.md`，目前仍是設計提案、尚未實作。
- [x] 2026-09-20 本機驗證上述 `0.1.26` 候選原始碼：`wsi.test:3010` DNS／HTTP 連續 30 次全數成功且 Agent PID 未變，正式 80 與 3010 入口最終均回傳 HTTP 200，驗證期間 Desktop／Agent／dnsmasq／Nginx error log 無新增內容。完整 `pnpm test` 通過 Desktop 100、Release 規則 20、Rust 298、macOS Helper 9，共 427 項；另有 7 項需外部 Runtime／PHP／GitHub 網路的 Rust 測試依設計 ignored。`pnpm lint`、Rust fmt、Clippy、Helper lint 與 `git diff --check` 通過；後續已完成 Windows 候選、Draft 與 Windows-first Stable Publish。
- [x] `0.1.26` Windows 候選已納入 Proxy HTTPS 上游修正：Proxy Core 同時支援完整的 `http://` 與 `https://` Target，TLS 使用系統信任庫，健康檢查依 scheme 使用 80／443，Desktop 說明同步更新。WSI 持久 Target 已由 `http://api.waysia.com` 調整為 `https://api.waysia.com`，保留 Port 3010、原 Origins 與 120 秒回應逾時。macOS dev 以同一筆問題資料、同一 72,559-byte POST 驗證：HTTP 上游回傳 `Connection reset by peer`，HTTPS 上游及正式 fabDev Proxy 均存檔成功；Proxy 13 項、Desktop 97 項測試、Clippy、TypeScript、rustfmt 與 `git diff --check` 通過。
- [x] App 啟動後每日自動檢查與設定頁手動檢查 Stable Manifest；離線或更新失敗不阻止 App 啟動。
- [x] 顯示版本、發布資訊、Release Notes、安裝包資料與下載進度；完整安裝包使用 `.part`、大小／SHA-256 驗證、原子改名及開啟前再次驗證。
- [x] 使用者確認後先走既有安全 Quit，停止 Web、MariaDB、受管程序與 Agent，再開啟 DMG／Setup.exe；不做背景自動覆蓋安裝。
- [x] 使用高於 `0.1.1` 的封裝版完成 App 更新驗收：Windows 實測 `0.1.2 → 0.1.3` 的偵測、下載、完整性驗證、Quit、開啟 Setup 與覆蓋更新；macOS 完成 `0.1.1 → 0.1.3` 覆蓋及安裝器回歸，失敗與重試由 Updater 測試覆蓋。
- [x] `v0.1.22` 已完成並發布 Proxy 健康狀態防抖、分散檢查時間、狀態轉換診斷紀錄，以及每條 Connection 1～360 秒的獨立上游回應逾時；TCP connect timeout 與等待 response headers 的 timeout 已分離，streaming body 不會被此設定提前中斷。
- [ ] 後續版本（版本號未指定）：改善 Windows App 線上更新的下載進度回報，避免按下開始後長時間停在 0%，再一次跳到 30～40%。
  - Windows Setup 目前切成 8 MiB 分段並最多使用 4 路並行下載，但只在完整分段完成後回報進度；約 49 MiB 的 Setup 每完成一段約增加 16%，兩段接近同時完成時便會一次跳到約 32～33%。下載前的 HTTP Range 支援驗證也可能增加第一次非零進度前的等待時間。
  - 保留既有 4 路並行、分段重試、取消、大小與 SHA-256 驗證；改為依各分段收到的網路 chunk 彙總實際下載 bytes，經節流後持續回報 Desktop，不等待完整 8 MiB 分段完成。
  - 分段重試不得重複累計 bytes；重試、取消、續傳及分段完成順序不同時，總進度必須正確、不得超過 100%，並避免無說明的大幅倒退。
  - UI 明確區分「檢查下載來源／Range 支援」、「下載中」、「合併分段」、「驗證 SHA-256」與「準備安裝」，非下載階段不得只顯示靜止的 0% 或 100%。
  - Windows 驗收標準：已有網路資料傳輸時，第一次可見進度應在 1 秒內出現；持續下載期間畫面更新間隔不超過 500 ms。若尚未收到資料，必須顯示目前處理階段；並驗證正常下載、慢速下載、四路完成順序不同、單段重試、取消及完整下載後驗章。
- [ ] 後續版本（版本號未指定）：加入 App Installer 官方 CDN 下載加速，固定以官方 CDN 為優先來源，Public GitHub Releases 保留為備援來源。
  - 先選定物件儲存／CDN 供應商與 fabDev 官方下載網域，確認支援 HTTPS、HTTP Range、長時間大檔傳輸及不可變版本路徑；同一版本檔案不得覆蓋，內容修正必須建立新的 App 版本。
  - 發布流程將完全相同的 Windows Setup／macOS DMG 同時上傳 GitHub Releases 與官方 CDN，並從未登入公開 URL 重新下載，確認兩邊檔案的名稱、大小、SHA-256 與發布候選逐位元一致；任一來源驗證未通過時不得宣稱下載加速已可用。
  - 第一版維持既有 App Manifest schema 與 GitHub Artifact URL；新版 Client 依 Manifest 的版本與檔名組合固定 CDN URL，不接受 Manifest、UI 或外部輸入指定任意鏡像網域。CDN 連線、Redirect、HTTP Range 或下載失敗時，自動清理該次不完整資料並回退至 Manifest 內已驗證的 GitHub Release URL。
  - 無論實際來源為 CDN 或 GitHub，都必須沿用系統 TLS、系統 Proxy、系統信任庫、取消、重試、續傳、大小限制與最終 SHA-256 驗證；CDN 網域及允許的 Redirect 必須使用程式碼白名單，禁止為了加速降低完整性或來源驗證。
  - Windows 保留現有分段並行下載，macOS 後續共用相同的安全下載流程；是否調整 8 MiB 分段或 4 路並行，必須先以目標 Windows／macOS 網路的首位元時間、平均速度、總耗時與重試率實測決定，不直接提高連線數。
  - 回歸測試至少涵蓋 CDN 成功、CDN 無法連線、Redirect 離開白名單、Range 不支援、錯誤大小、SHA-256 不符、分段重試、取消、續傳與 GitHub 備援成功；同時更新 [`PUBLIC_RELEASE_SPEC.md`](PUBLIC_RELEASE_SPEC.md) 的 GitHub-only 安全契約及發布驗證清單。
  - 既有已發布 Client 不認識 CDN；第一個支援 CDN 的版本仍由 GitHub 下載，安裝該版本後，後續 App 更新才會優先使用官方 CDN。
- [x] `v0.1.22` Windows PHP-CGI 已略過只適用 Unix PHP-FPM 的狀態端點，避免狀態輪詢持續收到 404 並重複寫入日誌；Site HTTP／PHP 流程未改。
- [x] Commit `1a2c420` 更新 Windows x64 GitHub Actions dependencies，將 `actions/checkout`、`actions/setup-node`、`actions/upload-artifact` 與 `pnpm/action-setup` 對齊 Draft workflow 已使用的 Node.js 24 相容版本並固定 Commit SHA；Run `34013969200` 全部成功且 Check Run annotations 為空，原 Node.js 20 棄用警告已消失。
- [ ] 提供可由一般本機瀏覽器操作的 Web UI；新增只綁定 loopback、具身分驗證與權限限制的 HTTP／WebSocket API，並讓前端在非 Tauri 環境改走該 API。
- [ ] 建立 PHP 8.3 Community Runtime 與升級偵測通知。
- [x] 提供 macOS／Windows 全域終端機 PHP shim；切換全域版本時由固定 shim 動態跟隨 `current`／`current.version`。macOS 以可還原標記停用 Herd PHP PATH，Windows 使用目前使用者 PATH，不修改 Machine PATH。
- [ ] 擴充 Composer／Artisan 與 Site-aware shim，依目前目錄選擇 Site PHP。
- [ ] 加入可進版控的 `fabdev.yml` Site 設定。
- [ ] 提供 Redis、LDAP、ODBC 等選配 PHP Extension 管理。
- [ ] 建立 `fabdev-mcp` 薄型轉接層；先提供每 Site 範圍的資訊、狀態與 DNS → HTTP／HTTPS → Nginx → PHP → MariaDB 診斷，再加入具確認、白名單與敏感資訊遮罩的變更工具。

#### Windows 安裝體驗清單

- [x] Windows NSIS 安裝包支援繁體中文、簡體中文與英文；手動啟動安裝包時，語言選擇必須是第一個畫面，即使已有先前保存的安裝語言也不可略過，並依 Windows 預設 UI 語言預選對應語言。App 既有的 `/UPDATE /P /R` 被動更新流程不得因語言選擇視窗而停住。
- [x] Windows Desktop 必須維持單一實例；再次啟動只還原、顯示並聚焦既有主視窗，不得建立第二個 Desktop 程序、主視窗或系統匣圖示，也不得另啟 Agent。
- [x] Repository Owner 已以 Commit `a1e83db7b6c71d692c1eddc4ccbcaea4ca9897a9` 的 Windows x64 候選完成實機驗收：無保存語言與已有保存語言時，手動安裝的第一個畫面可選三種語言；`/UPDATE /P /R` 不顯示語言視窗；連續啟動四次只保留一個 `fabDev` 與一個 `fabdev-agent`，既有視窗會取得焦點。此候選功能通過但版本仍誤標為 `0.1.19`，不得取代已發布的 `v0.1.19`。
- [x] Commit `9f505906731402f610f8ff731e602f5a24b44b3d` 的四個正式版本來源與 13 個 fabDev Cargo.lock 套件皆為 `0.1.20`；Windows x64 Run `33612756679` 成功產出 `fabDev_0.1.20_x64-setup.exe`。Installer Artifact ID `9839992623`，ZIP 為 49,361,493 bytes，GitHub Artifact ZIP SHA-256 為 `aee5cb3c4ad8544f2e4235f131dc2b32f397e243812929f55fd43c2178bbcf19`；Windows 解壓後的 Setup.exe 本體 SHA-256 為 `0ed14fd93c748adc6f5638ef03527375afbdc77a807202b03250e283538fb6c9`。
- [x] Repository Owner 已在 Windows 確認 Setup.exe `FileVersion = 0.1.20`、`ProductVersion = 0.1.20`；因功能程式碼未再變更，沿用上述實機功能 Gate，不重跑相同人工流程。
- [x] Draft workflow 提供 `release_scope=windows`，略過整個 macOS Job 與 macOS Artifact，只產生 Windows x64 App／Connect、六個 Windows Runtime、Windows-only App Manifest 與 Runtime Catalog；完整測試、lint、YAML 語法及 Draft 安全契約通過。
- [x] 建立 annotated Tag `v0.1.20` 與 Windows-only Draft，重新下載全部 20 個 Draft Assets 並核對 GitHub digest、`SHA256SUMS`、個別 checksum、App／Stable Manifest、Runtime Catalog、Archive、大小及 SHA-256；後續已補齊 macOS Assets、取得 Repository Owner 核准並完成 Stable Publish。

#### Windows 更新體驗清單

- [x] 以已安裝 `0.1.11` 實際執行 `0.1.11 -> 0.1.12` App 內更新，驗證 `/UPDATE /P /R` 不再顯示舊版移除／重新安裝流程。
- [x] Windows 更新按鈕改為「重新啟動並更新」，避免「退出並開啟安裝程式」讓使用者誤以為仍需操作 Installer。
- [ ] 顯示完整更新階段：下載、驗證、停止服務、安裝及重新啟動。
- [ ] 新版首次重新啟動後顯示更新成功版本，並說明 Sites、Runtime、PHP 設定與使用者資料已保留。
- [x] Windows App 更新下載加入停止／取消操作，並保留既有分段下載能力；0.1.14 回歸測試通過，下一個 Stable 補做 VM UI 中途取消驗收。
- [ ] 加入更新失敗回復入口：重新執行安裝、開啟錯誤紀錄、下載上一個 Stable 版本及還原更新前設定快照。
- [ ] 規劃統一更新中心，集中顯示 App、PHP、Node.js 與 MariaDB 的已安裝版本、可用版本及更新狀態。
- [x] Sites 提供一鍵診斷報告，涵蓋專案路徑、DNS、53／80／443、Nginx、HTTPS 憑證檔、PHP／FastCGI、MariaDB 與近期相關受管 Log，並遮罩敏感資料。
- [ ] 後續擴充全 App 診斷包，加入 Runtime 與 App 更新紀錄；目前 Site 診斷不宣稱包含這兩類歷程。
- [ ] 在實體 Windows x64 與 IIS／Herd 共存環境補做安裝、更新、衝突與長時間運行驗收。
- [ ] 正式散布需求成熟後加入 Windows Code Signing；目前 Unsigned Community Build 維持 SHA-256 驗證與 SmartScreen 說明。

### 選裝與跨平台後續

- [x] 依 [`RUNTIME_ONLINE_UPDATE_SPEC.md`](RUNTIME_ONLINE_UPDATE_SPEC.md) 完成歷史 Runtime Catalog v1 與 PHP 8.4.24 兩平台 Side-by-side 線上安裝；Windows x64 已由 `v0.1.12` 完成 CI、封裝、Publish、匿名 Feed 與真實線上重裝，macOS ARM64 已由 `v0.1.13` 完成本機安裝／更新、公開 Catalog／Package 與檔案級驗收。`v0.1.21` 起改由 [`RUNTIME_CATALOG_V2_SPEC.md`](RUNTIME_CATALOG_V2_SPEC.md) 的獨立 `fabdev-runtimes` Latest Catalog 持續提供兩平台 PHP 8.4.24。
- [x] 完成 macOS ARM64／Windows x64 Node.js 20／24 並存選裝、安裝／更新／移除、全域版本切換及動態 terminal shim。
- [x] 完成 Windows x64 Node.js／MariaDB 線上安裝與升級的發布驗收；`v0.1.11` Catalog、Agent、Desktop、可重現產包、Windows CI、封裝版 App、Stable Publish 與匿名 Feed 均已完成。
- [ ] 加入 `.nvmrc`／`fabdev.yml` 與選用的 Node.js 專案感知 CLI shim；多版本與全域版本已完成，不納入此待辦。
- [x] macOS ARM64 MariaDB 選裝服務。
- [x] Windows MariaDB 採 fabDev 管理的 Portable Runtime，資料、設定與升級流程已完成並發布驗收；不接管外部安裝版 MariaDB。
- [x] Windows Platform Adapter 與 Unsigned Community NSIS 安裝包。
- [x] 在 Parallels Windows 11 ARM 的 x64 模擬層以乾淨資料基線驗證安裝 → UAC Helper／Hosts → `demo.test` → PHP 切換 → 完整移除；實體 Windows x64 仍待補測。
- [ ] 在 Parallels Windows 11 驗證 `fabdev-connect.exe` → UAC → 多 Site hosts → `http://site-one.test`／`http://site-two.test` → 並行載入 → 中斷清理。
- [ ] Developer ID、notarization 與 `SMAppService` Signed Distribution。

#### macOS 功能對齊執行進度（盤點、P0 與 P1 本機實作已完成）

- [x] 以兩平台最後共同發布的 `v0.1.3` 為基準，完成 `v0.1.4` 至 `v0.1.11` Windows-only App 更新、Runtime Catalog、Node.js、MariaDB 與 Release 流程差異盤點。
- [x] P0：完成跨平台 Runtime 與更新能力契約；新增 macOS ARM64 PHP 8.4.24、MariaDB 12.3.2、Node.js 20／24 Catalog 產生器與 Manifest 資產入口，Agent 依目前平台／架構篩選並接受尚無本平台套件的 Catalog，PHP／MariaDB／Node.js UI 不再以 Windows-only 條件隱藏線上 Runtime。
  - 驗證：`pnpm test`、`pnpm lint`、Desktop production build 與 `git diff --check` 通過；Desktop 68 tests、Release Manifest 10 tests、Runtime 21 tests、Agent 20 tests 及 macOS Helper 9 tests 均通過。
  - 當時邊界：P0 只完成共用契約、Catalog／Manifest 產生能力、Desktop 顯示與回歸測試；後續已完成 macOS 本機 Runtime／DMG 候選及跨平台 Draft workflow，但公開 Feed、乾淨機下載與發布驗收仍依下列 P1／P4 執行。
- [x] P1：完成 macOS ARM64 PHP 8.4.24 線上安裝／更新，加入公開 Runtime Catalog、Package、下載驗證、安裝健康檢查與失敗清理。
  - 隔離相容依賴、本機 Community Package、真實 Archive 健康檢查、Online Agent Protocol、下載中斷續傳、篡改 cache 拒絕、Desktop UI 並存安裝、重啟持久性、固定 53／80 Site 與 PHP 8.4 回應均通過；`v0.1.13` 公開 Catalog／Package、大小、SHA-256 與匿名 HTTP 200 已完成檔案級驗收。因安裝程序未變，依既定規則不重跑公開 Feed 的 Desktop 安裝流程。
- [x] P1：完成 macOS ARM64 MariaDB 12.3.2 線上安裝／升級；更新時自動暫停服務，並保留既有 Data、Config、Log、啟動偏好與 PHP MariaDB 自動連線切換。
  - 執行中安全暫停、偏好保留、新版重啟、連線重套、失敗回滾、96 個 Mach-O、初始化、SQL 查詢與停止清理均通過；`v0.1.13` 公開 Catalog／Package、大小、SHA-256 與匿名 HTTP 200 已完成檔案級驗收。因安裝程序未變，沿用 P4 的資料保留與 Socket 自動切換驗收。
- [x] P1：完成 macOS ARM64 Node.js 20／24 並存安裝、更新、移除、全域版本切換及動態 `node`／`npm`／`npx`／`corepack` terminal shim；不得修改或接管 Homebrew、nvm、Herd 或系統 Node.js。
  - 兩版官方 Archive 驗證、Community Package、Desktop 並存安裝、20 → 24 全域切換及可還原 `.zprofile`／`.zshrc` shim 均通過；`v0.1.13` 公開 Catalog／Package、大小、SHA-256 與匿名 HTTP 200 已完成檔案級驗收。因安裝程序未變，沿用 P4 的實際安裝與全域切換結果。
- [ ] P2：將 App Installer 的分段、並行、退避重試、跨 App 重啟續傳、大小／SHA-256 與進度統計抽成兩平台共用下載流程。
- [ ] P2：完成 macOS「重新啟動並更新」流程；安全停止服務與 Agent，重新驗證 DMG，覆蓋 App，失敗時回復，成功後自動重新啟動，並保留 Sites、Runtime、憑證、MariaDB 資料與使用者設定。
- [x] P3：恢復兩平台 Draft Release workflow；建置 macOS ARM64 DMG 與 PHP／MariaDB／Node.js Runtime Assets，產生同時包含 macOS 與 Windows 的 App Manifest、Runtime Catalog 及 SHA-256 契約，且永不自動 Publish。
  - `v0.1.13` workflow 已觸發；Windows x64 App 與六個 Runtime Jobs 通過，macOS Job 因 PHP 7.4 打包健康檢查相容問題停止。依不重新打包決定，使用該 Run 已建好的 Windows 產物及 P4 已驗證的 macOS 產物組成 30 檔 Draft，完成重新下載驗證後人工 Publish；workflow 本身仍沒有自動 Publish 路徑。
- [x] P4：使用未標 Tag 的 macOS ARM64 候選版完成乾淨安裝、`v0.1.3` 覆蓋更新、下載中斷續傳、PHP／MariaDB／Node.js、HTTPS、Start／Stop、Safe Quit、自動重新啟動及資料保留驗收。
  - `v0.1.12` DMG 乾淨安裝與 `v0.1.3 → 0.1.12` 覆蓋均通過；PHP 8.4.24、MariaDB 12.3.2、Node.js 20.20.2／24.20.0 由隔離 Desktop UI 實際安裝，PHP 中斷續傳從 28,704,768-byte `.part`／56% 恢復。
  - `demo.test` 的 Site ID、檔案、`php.ini`、PHP 8.4、HTTPS、CA／leaf、MariaDB 資料列及 Runtime 安裝狀態均跨 Quit／重開保留；HTTP 301、HTTPS 200、Start／Stop、Safe Quit 與無殘留 Port／PID／Socket 通過。
  - P4 實機發現並修正 macOS Runtime `.part` 無法續傳、Node `.zprofile` 被 `.zshrc` PATH 蓋過、MariaDB 只更新 active PHP FPM Socket 三項缺口；均已加入聚焦回歸測試並通過完整 test／lint。
- [x] P4：共同版本 `0.1.13`、Commit／Push／固定 Tag、重新打包、30 檔 Draft、全部 Asset 重新下載驗證、Publish、latest Stable 與公開 Feed 檔案級驗證均已完成；依安裝／更新程序未變的規則，不重跑兩平台生命週期與完整 Runtime／HTTPS 人工流程，macOS 功能對齊至此結案。
- P5：依使用者決定不執行 macOS Intel x86_64；本次以 macOS ARM64 發布完成為終點，不宣稱 macOS 雙架構支援。

### 未來獨立產品：fabDev Server

- [ ] 未來另立 `fabDev Server` 產品；不得直接沿用 Desktop 本機開發模式，其 Control Plane、Data Plane、網路安全、備份、更新、監控及第一版驗收架構記錄於 `docs/FABDEV_ARCHITECTURE.md` 第 15 節。本項不納入也不阻擋目前單機、單人 fabDev Desktop Stable。

### fabDev Desktop 長期產品化驗收

以下壓力、長時間與共存測試屬於後續 Hardening，不代表 `v0.1.22` 目前沒有 Stable 發布證據：

- [ ] 可管理至少 100 個 Site，並同時啟用 20 個 Site，不得出現 UI、Registry 或服務狀態錯亂。
- [ ] 使用固定 ERP 測試 Fixture 驗證同時處理至少 50 個本機 HTTP 請求，過程不得出現請求錯誤或受管程序異常退出。
- [ ] Web Stack 與 MariaDB 連續運行 72 小時，不得出現程序遺失、持續性記憶體增長、Port、PID 或 Socket 殘留。
- [ ] Start All → Stop All → Start All、Quit → Relaunch 及 Agent Upgrade 等生命週期流程累計執行至少 500 次，不得殘留受管程序或破壞服務狀態。
- [ ] 強制終止 Nginx、PHP-FPM／PHP-CGI、MariaDB 或 Agent 後，必須能明確診斷並安全恢復，不得接管非 fabDev 程序。
- [ ] App、Agent、Helper 或 Runtime 更新失敗時，不得破壞既有 Site、Runtime、`php.ini`、MariaDB 設定或資料，並可回復至更新前的可用狀態。
- [ ] 在乾淨 macOS 與實體 Windows x64，以及安裝 Herd、Valet 或 IIS 的共存環境，完成安裝、啟動、PHP 切換、更新、衝突處理及完整移除驗證。
