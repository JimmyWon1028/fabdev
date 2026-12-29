# fabDev P0 Public Release Specification

> 建立日期：2026-08-28
>
> 適用範圍：macOS ARM64／Windows x64 Unsigned Community Build
>
> 狀態：`v0.1.0` Draft 因 macOS 驗收阻擋問題不得 Publish；`v0.1.1` 建立公開發布基線；`v0.1.21` 完成 App-only 與 Runtime Distribution 分離；`v0.1.32` 是目前 Latest Stable，依 Windows-first 順序發布 Windows x64 App，現已從相同 Tag Commit 補齊同版 macOS ARM64 Community DMG。

## 1. 目標

P0 建立可供人工下載、驗證及覆蓋安裝的公開發布基礎。第一階段只處理完整安裝包，不實作 App 內下載器、背景自動更新或 Runtime 線上安裝。

公開下載來源固定為：

```text
Repository: https://github.com/JimmyWon1028/fabdev
Download page: https://github.com/JimmyWon1028/fabdev/releases
Runtime repository: https://github.com/JimmyWon1028/fabdev-runtimes
Runtime download page: https://github.com/JimmyWon1028/fabdev-runtimes/releases
```

大型安裝包、Checksum 與版本 Manifest 放在 GitHub Releases，不使用 FTP。未來即使改用 GitHub Pages、物件儲存或自訂網域，也必須保留相同的 Manifest 資料契約。

## 2. P0 範圍與非目標

### 本階段包含

- Stable Channel 的版本與 Tag 規則。
- macOS ARM64 DMG 與 Windows x64 NSIS 安裝包命名。
- 公開 SHA-256、檔案大小與 App Release Manifest。
- Draft Release、人工驗證、Publish 與撤回流程。
- GitHub Release 頁面的人工下載流程。

### 本階段不包含

- App 內檢查、下載或啟動安裝包；此項屬於 P1。
- Tauri Updater 的差分或背景自動安裝。
- Apple Developer ID、notarization 或 Windows Code Signing。
- App Release 內混入 Runtime Catalog 或線上 Runtime Package；Runtime 線上發布由獨立 `fabdev-runtimes` 契約管理。
- GitHub Pages、自訂下載網站或自備 FTP／SFTP Server。
- 未經明確「重新打包」授權的 DMG／EXE 建置。

## 3. 發布 Channel

第一階段只啟用 `stable`。

| Channel | P0 狀態 | GitHub Release 類型 | 用途 |
| --- | --- | --- | --- |
| `stable` | 啟用 | 一般 Release | 經人工驗證的公開版本 |
| `beta` | 保留 | Pre-release | P1 以後的預覽版本 |

`stable` Manifest 不得指向 Draft 或 Pre-release。Beta 版不得取代 Stable 下載入口。

## 4. 版本與 Git 契約

- App 版本使用 SemVer，例如 `0.1.0`、`0.1.1`、`0.2.0`。
- Git Tag 使用 `v<version>`，例如 `v0.1.0`。
- 自 0.1.34 起，GitHub Release 名稱與發布說明主標題一律使用 `fabDev <version>`，例如 `fabDev 0.1.34`。手動發布、建立草稿與補齊平台時均沿用相同格式。標題不加 `v`、平台或發行通道後綴。內文直接列出已提供的安裝包，不使用「Windows-first」字樣。
- Tag 必須建立在已通過發布檢查的 `main` Commit。
- 公開過的 Tag 與已存在平台的安裝包不得覆蓋或重用；任何程式內容修正都必須增加版本號並建立新 Release。
- Repository Owner 若明確要求 Windows-first Publish 後以同一 App 版本補齊原本缺少的 macOS 平台，可新增同版本 DMG 與 checksum，並只為加入新平台而替換 `SHA256SUMS`、`fabdev-app-v1.json`、`fabdev-stable-v1.json` 與 Release Notes。既有 Windows Binary、其個別 checksum、版本、Tag、Commit、`publishedAt` 與 GitHub Release ID 必須保持不變；這是缺少平台補齊，不可用於修正或替換已發布 Binary。
- Draft 可刪除重建；一旦 Publish，就視為外部可能已下載。

目前版本必須在下列來源完全一致：

```text
package.json
apps/desktop/package.json
apps/desktop/src-tauri/tauri.conf.json
Cargo.toml [workspace.package]
```

發布前需從安裝包內再次讀取實際 App 版本，不得只相信檔名。

## 5. Release Asset 契約

### 5.1 App 安裝包

| 平台 | Release Asset 名稱 | 安裝方式 |
| --- | --- | --- |
| macOS ARM64 | `fabDev-Community-<version>-macos-arm64.dmg` | 下載後開啟 DMG，執行既有安裝程序 |
| Windows x64 | `fabDev-Community-<version>-windows-x64-setup.exe` | Quit fabDev 後執行 Current User NSIS |

每個公開安裝包都必須同時提供：

```text
<asset-name>.sha256
```

Release 另外提供彙總檔：

```text
SHA256SUMS
fabdev-app-v1.json
fabdev-stable-v1.json
```

`fabdev-app-v1.json` 是該版本的版本化 Manifest；正常發布後保持不變。若依第 4 節的明確同版平台補齊例外加入原本缺少的平台，可在既有 Binary 完全不變的前提下更新一次。`fabdev-stable-v1.json` 內容與它相同，但使用固定檔名，供 GitHub Latest Release URL 取得目前 Stable 版本。

`SHA256SUMS` 收錄所有安裝包，不收錄 Manifest 或 `.sha256` 檔，避免產生循環 Checksum。

### 5.2 已取消的 fabDev Connect

`v0.1.32` 已在兩平台取消局網分享，App Release 不再提供獨立 Connect.exe 或其 checksum。Windows 候選／Draft 流程不建置或上傳 Connect，App Release 產生器拒絕 `--windows-connect-x64` 與對應 API 輸入。保留既有相容性清理程式及舊版 Release，不更改已發布 Installer 或 Tag。

Windows-first App Release 為 5 個 Assets（Installer、個別 checksum、總表及兩份 Manifest）；補齊 macOS 後為 7 個 Assets（兩個 Installer、兩份個別 checksum、總表及兩份 Manifest）。

### 5.3 Runtime Package

PHP、MariaDB 與 Node.js 的線上安裝包使用獨立 Runtime Catalog，固定由 [`JimmyWon1028/fabdev-runtimes`](https://github.com/JimmyWon1028/fabdev-runtimes) 的 `catalog-vN` Release 發布。`JimmyWon1028/fabdev` 的 App Release 不得包含 Runtime Catalog、線上 Runtime Package 或其 checksum；App 與 Runtime 的 Release、版本、Tag 與更新生命週期完全分離。

`catalog-vN` 同時是可保存 Package 的 GitHub Release，但每次 Catalog 換版不必重新上傳所有 Package。Catalog Manifest 可以引用較早 Release 中已驗證且未變更的 Package URL；例如 `catalog-v2` 只移除 Node.js 20.20.2，`catalog-v3` 恢復時仍引用 `catalog-v1` 的相同檔名、大小與 SHA-256。若同一 Runtime 版本需要重新打包，Package 可在新的 Release Tag 下沿用相同檔名，但 URL、大小與 SHA-256 必須由新的 Catalog sequence 明確宣告；已發布的舊 Package Asset 不得覆蓋。

目前 Latest `catalog-v7` 使用 Runtime Catalog schema v2，`catalogSequence=7`、最低 App `0.1.32`、最低 Agent Protocol `37`，列出 Windows x64 12 項與 macOS ARM64 11 項。Client 依 Latest 固定 URL 取得清單，首次開啟 Runtime 頁面或使用者重新整理時重新下載；已接受的 sequence 不得回退或以不同內容重用。

App 安裝器內部為了首次啟動而內建的 Runtime 不屬於公開線上 Runtime Asset，仍隨 App Installer 一起驗證。`scripts/generate-app-release-manifest.mjs` 必須拒絕 `--runtime-package-dir`，避免日後把獨立 Runtime 重新混入 App Release。

## 6. App Release Manifest v1

每個 Stable Release 都必須附上 UTF-8 JSON：

```json
{
  "schemaVersion": 1,
  "product": "fabdev",
  "channel": "stable",
  "version": "0.1.0",
  "tag": "v0.1.0",
  "publishedAt": "2026-08-28T00:00:00Z",
  "releaseUrl": "https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.0",
  "releaseNotesUrl": "https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.0",
  "unsignedCommunityBuild": true,
  "integrity": "sha256",
  "compatibility": {
    "agentProtocolVersion": 32,
    "requiresFullInstaller": true
  },
  "artifacts": [
    {
      "platform": "macos",
      "architecture": "arm64",
      "minimumOsVersion": "13.0",
      "fileName": "fabDev-Community-0.1.0-macos-arm64.dmg",
      "url": "https://github.com/JimmyWon1028/fabdev/releases/download/v0.1.0/fabDev-Community-0.1.0-macos-arm64.dmg",
      "size": 123456789,
      "sha256": "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef",
      "signature": null,
      "installMode": "open-dmg"
    },
    {
      "platform": "windows",
      "architecture": "x64",
      "minimumOsVersion": "11",
      "fileName": "fabDev-Community-0.1.0-windows-x64-setup.exe",
      "url": "https://github.com/JimmyWon1028/fabdev/releases/download/v0.1.0/fabDev-Community-0.1.0-windows-x64-setup.exe",
      "size": 48324392,
      "sha256": "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789",
      "signature": null,
      "installMode": "run-installer-after-quit"
    }
  ]
}
```

以上數值只是格式範例，不得直接用於實際 Release。實際 Manifest 必須由該次建置產物計算。

### 6.1 欄位規則

- `schemaVersion`：固定為整數 `1`；不相容變更必須增加版本。
- `product`：固定為 `fabdev`。
- `channel`：P0 固定為 `stable`。
- `version`：不含 `v` 的 SemVer，必須與 App、Tag 及檔名一致。
- `tag`：必須等於 `v<version>`。
- `publishedAt`：UTC RFC 3339 時間。
- `releaseUrl`、`releaseNotesUrl`：必須使用 HTTPS。
- `unsignedCommunityBuild`：P0 固定為 `true`。
- `integrity`：P0 固定為 `sha256`。
- `agentProtocolVersion`：安裝包內 Agent Protocol 的實際版本。
- `requiresFullInstaller`：P0 固定為 `true`。
- `artifacts`：只列出已實際建置及完成平台驗收的安裝包。
- `size`：實際 byte 數，必須大於 0。
- `sha256`：64 個小寫十六進位字元。
- `signature`：P0 固定為 `null`，不得填入 `community-ad-hoc` 冒充發布簽章。
- `installMode`：macOS 使用 `open-dmg`；Windows 使用 `run-installer-after-quit`。

P1 實作 Manifest Parser 時，未知欄位可以忽略；未知 `schemaVersion`、Platform、Architecture 或 `installMode` 必須拒絕自動處理並退回人工下載頁。

### 6.2 固定與版本 URL

人工下載頁：

```text
https://github.com/JimmyWon1028/fabdev/releases
```

目前 Stable Manifest 的候選固定 URL：

```text
https://github.com/JimmyWon1028/fabdev/releases/latest/download/fabdev-stable-v1.json
```

版本化 Manifest URL（正常發布後不可變；同版缺少平台補齊例外見第 4 節）：

```text
https://github.com/JimmyWon1028/fabdev/releases/download/v<version>/fabdev-app-v1.json
```

固定 URL 只有在 P1 實作前完成未登入 `200`、Redirect、Cache 與內容驗證後，才可寫入 App。P0 先將 GitHub Releases 頁面視為正式的人工作業入口。

### 6.3 Release Asset 產生器

`scripts/generate-app-release-manifest.mjs` 會驗證四個版本來源及 Rust／TypeScript Agent Protocol 一致，將已存在的安裝包複製成標準 Release Asset 名稱，並產生：

```text
<asset-name>.sha256
SHA256SUMS
fabdev-app-v1.json
fabdev-stable-v1.json
```

使用方式：

```bash
pnpm run release:prepare -- \
  --version 0.1.0 \
  --published-at 2026-08-28T12:34:56Z \
  --output-dir artifacts/releases/v0.1.0 \
  --macos-arm64 artifacts/fabDev-Community-0.1.0-macos-arm64.dmg \
  --windows-x64 artifacts/windows-x64/FabDev_0.1.0_x64-setup.exe
```

macOS 或 Windows 安裝包至少提供一個；不接受已取消的 Connect 輸入。`--published-at` 必須是已決定的 UTC RFC 3339 秒數，確保使用相同輸入可得到相同 Manifest。輸出目錄必須尚不存在，工具不會覆蓋先前整理的 Release Assets。

此工具不會執行 Tauri／Cargo 建置、不會建立 Tag 或 GitHub Release，也不會上傳或 Publish。只有使用者明確授權「重新打包」後，才能先產生新的 DMG／EXE 再交給此工具整理。

聚焦測試：

```bash
pnpm run test:release
```

## 7. 完整性與安全邊界

P0 的 SHA-256 可以偵測下載中斷或檔案內容不一致，但不是正式的發布者身分簽章。若 GitHub Account 或 Release 同時遭修改，SHA-256 與安裝包可能一起被替換。

因此 P0 必須遵守：

- 只使用 `https://github.com/JimmyWon1028/fabdev` 及其 GitHub Release Redirect。
- 發布者 GitHub Account 啟用強式登入保護。
- Publish 後不替換同一版本 Asset；修正時建立新版本。
- Release Notes 明確標示 `Unsigned Community Build`。
- macOS 指示使用者核對 SHA-256，並說明 Gatekeeper 警告。
- Windows 指示使用者核對 SHA-256，並說明 SmartScreen 警告。
- 不把 ad-hoc code signing、`community-ad-hoc` 或 HTTPS 當成正式 Code Signing。
- 安裝包不得包含 Token、私鑰、真實客戶資料或建置電腦絕對路徑。

正式 Ed25519 Release Manifest 簽章、Apple Developer ID 與 Windows Code Signing 留到 P3。

## 8. Draft Release 流程

1. 指定候選版本與 Release Commit；凍結版本範圍。
2. 同步四個版本來源並確認 `main` 工作樹乾淨。
3. 執行 `pnpm test`、`pnpm lint` 與 `git diff --check`。
4. 使用者明確核准「重新打包」後，才建立 DMG／EXE。
5. 驗證安裝包內容、實際版本、架構、大小、內外層 SHA-256 與 Runtime 清單。
6. 產生每檔 `.sha256`、`SHA256SUMS`、`fabdev-app-v1.json` 與 `fabdev-stable-v1.json`。
7. 建立 `v<version>` Tag 及 GitHub Draft Release；不得直接 Publish。
8. 上傳符合第 5 節命名的 Assets。
9. 從 GitHub Draft Release 重新下載所有 Assets，重新計算大小與 SHA-256。
10. 首次發布或安裝／更新程序變更時，在乾淨 macOS／Windows 執行安裝、啟動、`demo.test`、覆蓋更新及移除驗收；程序未變時依既有驗收沿用規則，不重跑人工流程。
11. 人工核對 Release Notes、支援平台、Unsigned 警告與已知限制。
12. Repository Owner 明確核准後才 Publish。

Draft Release 建立、Tag Push、Asset Upload 與 Publish 都屬於外部狀態變更，必須分別在使用者授權範圍內執行。

### 8.1 Draft-only GitHub Actions workflow

`.github/workflows/release-draft.yml` 只接受 `workflow_dispatch` 手動觸發，不接受 Push、Pull Request、排程或 Release 事件。執行前必須先由人工建立並推送已核准的 `v<version>` Tag；workflow 使用 `--verify-tag`，不會自行建立或移動 Tag。

手動執行時必須提供 `release_scope`（`all`、`windows` 或 `macos`）、Stable SemVer、固定的 UTC `publishedAt`，並分別輸入完全相符的：

```text
REPACKAGE v<version>
DRAFT v<version>
```

前者代表這次執行已取得 App 重新打包授權，後者只授權建立或補齊 Draft。`release_scope=all` 會在 GitHub Hosted `macos-15` ARM64 與 `windows-latest` 建置、測試及整理跨平台 App Assets；`release_scope=windows` 是 Windows-first 技術範圍，必須略過整個 macOS Job、macOS Artifact 下載與 DMG 打包，先建立 Windows x64 Installer、目前只列 Windows x64 的 App Manifest 與 checksum，共 5 個 Assets。這只代表推送與發布順序，不得把產品或版本描述為 Windows-only。`release_scope=macos` 只適用於同一 Tag 已存在且仍未發布、目前只有 Windows x64 Assets 的 Windows-first Draft：必須略過全部 Windows Build Jobs，重新下載並驗證既有 5 個 Windows App Assets，只建置 macOS ARM64 DMG，再加入 DMG 與 checksum，並替換 `SHA256SUMS`、App Manifest 與 Stable Manifest；既有 Windows Binary 不得重新建置或覆蓋。補齊後必須維持 `draft=true`、`published_at=null`，重新下載全部 7 個 App Assets 並逐位元核對。任何 scope 都不得建立、下載或上傳線上 Runtime Package 或 Runtime Catalog。macOS 只沿用既有 ad-hoc signing，不得加入 Apple Developer ID、notarization、stapling、Hardened Runtime、簽章憑證或 CI Secret。只有最後的 `create-draft` Job 具有 `contents: write`；其餘 Job 都是 `contents: read`。所有第三方 Action 固定到完整 Commit SHA。

初次建立固定使用 `gh release create --draft --verify-tag --latest=false`。`release_scope=macos` 補齊既有 Draft 時，只使用 `gh release upload --clobber` 新增 macOS Assets 並替換共用 checksum／Manifest，再更新 Draft Notes；兩條路徑都不包含 Publish 指令。完成後會從 GitHub Releases 清單確認 Release 仍為 Draft；不能使用 Published Release 的 Tag 查詢端點驗證未發布 Draft。

#### 已發布 Windows-first Release 的同版 macOS 補齊

現有 Draft-only Workflow 不會修改已發布 Release。若 Repository Owner 在 Windows-first Publish 後明確要求同版補齊 macOS，必須使用 Tag 內相同程式碼與四個一致的版本來源建立既有 ad-hoc Unsigned Community DMG，完整執行測試、lint、Disk Image、內層 checksum、版本、ARM64 架構與簽章驗證，再下載目前公開的 Windows Assets 作為不可變輸入，重新產生 7 個跨平台 App-only Assets。

上傳順序固定為：先新增 DMG 與其個別 checksum，確認 GitHub API 的大小及 digest；再以 `--clobber` 替換 `SHA256SUMS`、`fabdev-app-v1.json`、`fabdev-stable-v1.json`。不得覆蓋 Windows Setup 或其個別 checksum，不得改版本、移動 Tag、建立新 Tag、重打 Windows、加入 Runtime Asset，亦不得改變原 Manifest 的 `publishedAt`。最後必須從公開 URL 重新下載全部 7 個 App Assets，逐位元比對、驗證兩個 Installer 的總表與個別 SHA-256，並確認 Latest Manifest 同時只有 Windows x64 與 macOS ARM64 App Installer。

`v0.1.0` 已在取得 Tag Push、重新打包與 Draft Release 授權後實際執行。macOS ARM64 與 Windows x64 建置、測試及 Artifact 上傳成功；Draft 內 9 個 Assets 已重新下載，總表與個別 SHA-256、Manifest 記錄的大小與 Hash、兩份 Manifest 的逐位元一致性，以及 DMG 內部 checksum 均通過。此結果只代表 Draft Asset 完整，不代表已完成乾淨機安裝驗收或 Publish。這是 0.1.21 App-only 改造以前的歷史驗收紀錄。

### 8.2 `v0.1.0` macOS 驗收紀錄

從 Draft 重新下載的 DMG 已完成管理員安裝，並確認 Helper、Resolver、`demo.test` DNS／HTTP／HTTPS、憑證 SAN、Login Keychain 信任與空白 Proxy 清單。驗收同時發現三項 P0 阻擋問題：Community 首次初始化沒有保存範例 Site Home，可能掃描其他本機專案；macOS App 選單的原生 Quit 會繞過 Agent 與服務清理；移除程序無法撤銷舊資料留下的 fabDev CA。

原始移除程序已清除 App、Helper、資料與 Demo；殘留 CA 以精確 Fingerprint 人工清除，並恢復安裝前保留的外部 Resolver。人工補救只能讓本機回到安裝前狀態，不代表 `v0.1.0` 安裝包通過移除驗收。

這三項問題的修正只進入後續程式碼，不得移動或重用 `v0.1.0` Tag，也不得覆蓋既有 Draft Assets。必須增加 Patch 版本、重新取得打包與 Draft 授權，再從首次安裝開始重跑 macOS 覆蓋更新及移除驗收。`v0.1.0` Draft 維持未發布。

### 8.3 `v0.1.1` Draft 驗證

`v0.1.1` 的正式版本來源與 Cargo workspace lock 已同步，完整測試與 lint 通過；annotated `v0.1.1` Tag 固定指向 Release Commit `8d70808`。取得重新打包授權後，本機 macOS ARM64 Community DMG 已建立，外層 SHA-256、Disk Image checksum、27 個內層檔案、App／Build 版本、ad-hoc 簽章、ARM64 Desktop／Agent／CLI、四個固定內建 Runtime 與新版移除程序均通過檢查。

取得 Draft Release 授權後，GitHub Actions Run `33222168031` 已從固定 Tag Commit `8d70808` 完成 macOS ARM64、Windows x64 與 Draft 建立 Job。建立當時 Release 保持 `draft=true`、`published_at=null`；完成後續平台驗收及 Repository Owner 核准後，`v0.1.1` 已另行 Publish。原 `v0.1.0` Draft 仍保持不變。

Draft 內 9 個 Assets 已全部重新下載驗證。`SHA256SUMS` 與三份個別校驗檔均通過，兩份 Manifest 逐位元一致，並確認 `requiresFullInstaller=true`、簽章欄位為 `null`、Connect 未混入 App 安裝包清單。DMG 為 99,295,774 bytes、SHA-256 `24849fd966de2f61c4641056f9ab1c6b0b0ed59308f2e9b3cb6388cdf60ddb28`；Windows Setup 為 48,332,278 bytes、SHA-256 `5bd0c91c8885e855c03865aba9909b02c26ee2e73503450c1af27fa3fd310319`；Connect 為 749,568 bytes、SHA-256 `2082d724e809a04111a78a74fe7f0aadd021218569a4589a8c6b7b9fd0a4710f`。DMG Disk Image checksum、內部 27 個校驗項目、App／Build `0.1.1`、ad-hoc codesign、ARM64 Desktop／Agent／CLI、新版移除程序及公開內容邊界均通過。

這一階段只代表 Draft Assets 與封裝內容完整；Windows 安裝與 Publish 驗收結果分別記錄於第 8.5 與 9.1 節。

### 8.4 `v0.1.1` macOS 驗收紀錄

從 Draft 重新下載並驗證的 DMG 已在恢復至 fabDev 未安裝基線的 Mac 完成管理員首次安裝。App、Community Helper、Protocol 32 Agent、DNS、Nginx 與 PHP-FPM 正常啟動；初始化只有 `demo.test`，Proxy 清單為空，Site Home 已保存為 Demo 父目錄，App 重啟後仍未匯入其他本機專案。既有的相容 Resolver 與外部 System／Homebrew MariaDB 在安裝、運行及移除期間均未被修改或接管。

以實際 macOS App 選單執行 `Quit fabDev` 後，Desktop、Agent、dnsmasq、Nginx、PHP-FPM、Proxy 與內部 53535／8080／8443 listener 全部清理。替 `demo.test` 啟用 HTTPS 後，Login Keychain CA 信任、HTTP 301、HTTPS 200、leaf certificate SAN 與 CA chain 均通過。

同版覆蓋更新保留原 Site ID、Site Home、HTTPS、CA／leaf certificate、Demo、空白 Proxy 與 Resolver 指紋；更新後手動開啟 App 可正常恢復服務。完整移除已清除 App、Helper、資料、Demo、CA、受管程序及 53／80／443／53535／8080／8443 listener，本次 App、資料與 Demo 分別移至垃圾桶且可復原。覆蓋安裝結束後未觀察到 App 保持運行，若將更新後自動重新開啟列為發佈條件，仍需在另一個 macOS Session 重現確認。

加入 quarantine 屬性的 Draft DMG 副本保持原 SHA-256；Gatekeeper 對內部 ad-hoc、無 Team ID 的 App 回報 rejected，符合 Unsigned Community Build 的已知限制。實際管理員首次安裝與 Helper 更新已在前述生命週期驗收通過；53／80／443 衝突腳本確認會在寫入 Helper 前停止，但因驗收結束後 sudo 授權已失效，本次未再次建立實際特權 Port 衝突。

### 8.5 `v0.1.1` Windows 驗收紀錄

從 Draft 重新下載的 Windows x64 Setup 已在 Parallels Windows 11 ARM VM 以 x64 模擬執行，檔案大小為 48,332,278 bytes，SHA-256 為 `5bd0c91c8885e855c03865aba9909b02c26ee2e73503450c1af27fa3fd310319`。先從保留資料的 `0.1.0` 執行 Current User 靜默覆蓋更新，Installer exit code 為 0，登錄版本更新為 `0.1.1`，SQLite SHA-256 保持 `525a44e957b1c1f0b6c3c103ff7d8f8ee6b1baea2ff4def4d6ec8492a9ccce8b`，原 `demo.test` Site ID、Site Home、PHP 8.2 與空白 Proxy 均保留。

更新後 Agent Protocol 32、Nginx 1.30.4、PHP 7.4.33／8.2.33 均正常。Start → Stop → Start 完成，Stop 後 fabDev 管理的 Nginx／PHP 與 80／443 listener 全部清除；兩個 PHP 版本切換後 `http://demo.test` 都回傳 HTTP 200 與對應版本。Desktop 使用 Windows GUI subsystem，背景 Nginx／PHP 行程皆位於 fabDev Runtime，沒有 fabDev 衍生的額外 Terminal 行程。

解除安裝 exit code 為 0，移除登錄、Desktop、Agent、Helper、Uninstaller、受管 Hosts、程序與 listener；使用者 `data` 與既有 Connect 設定依保留政策留在原目錄。為建立乾淨基線，保留資料整包移至 VM 內具名可復原備份後，再次安裝同一 Setup。首次啟動前沒有資料目錄或 Connect 設定；首次啟動後唯一 Site 為 `demo.test`、Proxy 清單為空、Site Home 為 `C:\Users\jimmywon\Sites`，PHP 7.4.33／8.2.33 與 HTTP 200 均通過。

Draft Connect 為 749,568 bytes，SHA-256 `2082d724e809a04111a78a74fe7f0aadd021218569a4589a8c6b7b9fd0a4710f`；從 Parallels Shared Folder 啟動後成功轉存相同雜湊的本機 Runtime，並以 `runas --elevated` 執行。Connect 正確拒絕接管本機 fabDev 已存在的同名 `demo.test` Hosts 紀錄。Connect 的多 Site 實際轉送與中斷清理仍屬 P2，不作為本次 P0 NSIS 發布阻擋條件。

此環境證明 GitHub Actions 產生的 Windows x64 binary 可在 Windows 11 ARM 的 x64 模擬層完成安裝與生命週期驗收；乾淨實體 Windows x64、SmartScreen 簽章信譽及 IIS／Herd 共存仍是後續驗收邊界。

### 8.6 `v0.1.2` 本機 macOS 候選包驗證

取得 `0.1.2` 重新打包授權後，六個專案版本來源與 Cargo workspace lock 已同步。完整測試、Release Script、lint、rustfmt、Clippy 與 Swift lint 通過；本次只建立本機 macOS ARM64 Community 候選包，不包含 Commit、Push、Tag、Draft Release 或 Publish。

`fabDev-Community-0.1.2-macos-arm64.dmg` 為 98,639,468 bytes，SHA-256 為 `4b718f1f639347e93531ea192c5064883620f9fd09f509f0185fb0df2a754c2b`。Disk Image checksum、27 個內層 SHA-256、App／Build `0.1.2`、ad-hoc codesign、ARM64 Desktop／Agent／CLI、dnsmasq 2.93、Nginx 1.30.4、PHP 7.4.33／8.2.33、安裝／移除程序來源一致性與公開內容邊界均通過；包內沒有 PHP 8.4、MariaDB、SQLite、憑證私鑰、環境檔或客戶識別內容。

本機候選包 Hash 不取代未來 GitHub Actions Draft Asset 的重新下載與逐位元驗證，也不代表 `0.1.1 → 0.1.2` App 內線上更新、macOS 覆蓋安裝或 Windows x64 生命週期已完成驗收。

### 8.7 `v0.1.3` Draft 與平台驗收

`0.1.2` 封裝驗收在 macOS 大小寫不敏感磁碟發現安裝器會把同一 App 的新舊大小寫名稱誤判為兩份；`0.1.3` 以 inode 判斷同一實體 App 並保留真正重複安裝的拒絕保護。六個版本來源與 Cargo workspace lock 已同步，Tag 固定在 Commit `1d6625d42e16e65e2b188a5da2c4c4774f784f74`。

取得重新打包、Tag、Draft 與驗收授權後，GitHub Actions 完成 macOS ARM64、Windows x64 與 Draft Release Jobs。Draft 內 9 個 Assets 已重新下載，大小、`SHA256SUMS`、三份個別 checksum、兩份 Manifest、DMG 內部 27 項 checksum、版本、架構、ad-hoc 簽章與公開內容邊界全數通過：

- macOS DMG：99,976,348 bytes，SHA-256 `96d6e49f363cd257b97e83dda0d4ada8793b6cf8bffcb93de49576b66d318a9e`。
- Windows Setup：48,728,655 bytes，SHA-256 `fdb9fe3830791be471311f701d7ba1c4e8877e4ae3d7fa3a3e7b03b66aec4254`。
- Windows Connect：749,568 bytes，SHA-256 `4d18c1578d6c33649ced95417d4503ab7ddd08538f478fc5ce0fcbe8a97540a8`。

macOS ARM64 完成 `0.1.1 → 0.1.3` 覆蓋更新、資料保留、`demo.test`、PHP 8.2.33 與安全 Quit 清理。Parallels Windows 11 ARM64 的 x64 App 相容環境完成 `0.1.1 → 0.1.3` 人工覆蓋、解除安裝資料保留與重新安裝，並另以封裝版 `0.1.2` 實際走 App 內新版偵測、下載、大小／SHA-256 驗證、安全 Quit、開啟 Setup、覆蓋安裝及重新啟動。更新後 Desktop／Agent 皆為 `0.1.3`、Protocol 32，原 Site ID、Site Home、空白 Proxy 與 HTTP 200／PHP 8.2.33 均保留。

### 8.8 `v0.1.20` Windows-only Draft 與 macOS 補齊驗證

Repository Owner 通過 `0.1.20` Windows 安裝語言、單一實例、Setup.exe SHA-256、FileVersion 與 ProductVersion Gate 後，明確授權建立 Windows-only Draft。Annotated Tag `v0.1.20` 固定在 Commit `441972ea02d5d78d675e952b0dee1d2d14bb1a97`；GitHub Actions Run `33625130392` 的 Windows x64 Runtime、Installer 與 Draft Jobs 全數成功，macOS Job、Artifact 下載及跨平台 Manifest 步驟均為 skipped。

Draft Release ID `381210149` 建立當時含 20 個 Windows-only Assets、319,688,655 bytes。全部重新下載後，GitHub API digest `20/20`、`SHA256SUMS` 的八個主要 Assets、八份個別 checksum、App／Stable Manifest、六個 Runtime Archive 與 Runtime Catalog sequence 14 均通過；App Manifest 只包含 `0.1.20` Windows x64 Installer，Catalog 只包含六個 Windows x64 Runtime，沒有 macOS 項目。Windows Setup SHA-256 為 `0344df9ae72aa2dcb306510e137c069e3e213ca50deca9ebc28b4bd5b733fbc7`，App／Stable Manifest 為 `907ba0bc8cbef919ad28b598c875fc0b7196a9d617c9d2afa56d014b620bc4d0`，Runtime Catalog 為 `926147f79c64b667ac3e4dc36b05fd3fbb30e549b059679dc942f42d86cc7057`。在這個 Windows-only 驗證階段，Release 維持 `draft=true`、`published_at=null`，公開 Latest 仍為 `v0.1.19`；此驗證不構成 Publish 授權。

後續依明確補齊授權執行 `release_scope=macos`。前兩次 macOS Jobs 均成功並揭露 Draft 續跑的 Tag 保留與 20／30 Asset 邊界，已由 Commit `437be40`、`633ea9f` 修正；完整修正版 Run `33646813350` 的 Request、macOS ARM64 Runtime、完整測試、lint、Unsigned Community DMG、Artifact 與 Draft Jobs 全數成功，Windows Jobs 均 skipped。Release ID 不變，補齊完成當下含 30 個跨平台 Assets、685,491,934 bytes；CI 最後 Gate 重新下載全部資產並通過 13 個 `SHA256SUMS` 項目、13 份個別 checksum、Windows／macOS App Manifest 與 10 項 Runtime Catalog sequence 14。`SHA256SUMS`、App／Stable Manifest、Runtime Catalog、DMG 的 SHA-256 依序為 `d409ea736226e66b494ba4314cbcdddc9fa0dbad1f2cac10f064d31abf0f0b08`、`54b77c2a39850cf1ce27e1324c5c0825ca98de2a57f991e30847650e93ebd979`、`141e992b94463332edbe63211ade7ac39b7a0c8d0d86cdb46768f37d2e7a132f`、`2a8574b94193cbee6711222d529976ca77981c3ac37e49dd417b41e8aec44c87`。macOS 仍使用既有 ad-hoc Community 規格，沒有加入 Apple Developer ID、notarization、stapling 或 Hardened Runtime。在這個補齊驗證階段，Release 仍為 `draft=true`、`published_at=null`，公開 Latest 仍為 `v0.1.19`；後續 Publish 結果記錄於第 9.5 節。

## 9. Publish 後驗證

- 以未登入狀態開啟 Release 頁面及每個 Asset，狀態必須成功。
- 從公開 URL 重新下載安裝包並核對大小與 SHA-256。
- 驗證 `SHA256SUMS`、版本 Manifest 與 Release Assets 完全一致。
- 驗證 Stable 固定 Manifest URL 指向同一版本；若固定 URL 尚未啟用，P0 只公布 Release 頁面。
- 驗證 Source Tag 指向 Release Commit，且沒有重用或移動 Tag。
- 確認沒有意外發布 GitHub Actions 暫存 Artifact、Log 或內部 Runtime 開發包。
- 記錄最終 Release URL、Commit、Tag、Asset 大小及 SHA-256。

### 9.1 `v0.1.1` Stable Publish 執行結果

Repository Owner 明確核准後，GitHub Release `378823889` 已於 `2026-08-29T01:54:37Z` 發布為 Stable；狀態為 `draft=false`、`prerelease=false`，並已成為 GitHub 最新正式 Release：

```text
https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.1
```

- 未登入開啟 Release 頁面回傳 HTTP `200`。
- 9 個公開 Assets 已由版本公開 URL 全部重新下載；檔案大小與發布前 Draft 驗收版本一致。
- `SHA256SUMS` 與三份個別 `.sha256` 全數通過；DMG、Windows Setup 與 Connect 的 SHA-256 分別為 `24849fd966de2f61c4641056f9ab1c6b0b0ed59308f2e9b3cb6388cdf60ddb28`、`5bd0c91c8885e855c03865aba9909b02c26ee2e73503450c1af27fa3fd310319`、`2082d724e809a04111a78a74fe7f0aadd021218569a4589a8c6b7b9fd0a4710f`。
- `fabdev-app-v1.json` 與 `fabdev-stable-v1.json` 逐位元一致；內容為 Stable `0.1.1`、`requiresFullInstaller=true`，兩個 App artifact 的 `signature` 均為 `null`。
- 9 個發布後公開檔案均與發布前 Draft 驗收版本逐位元一致，沒有在 Publish 過程替換 Asset。
- 遠端 annotated `v0.1.1` Tag 的 peeled Commit 仍為 `8d70808a43fb3f2f5406c0e572c2b6e4e51f0350`，沒有移動或重用 Tag。
- Release 只有預期的 Community DMG、Windows Setup、Connect、Checksum 與兩份 Manifest，未包含 Actions 暫存 Artifact、Log 或內部 Runtime 開發包。

### 9.2 `v0.1.3` Stable Publish 執行結果

Repository Owner 明確核准後，GitHub Release `379130930` 已於 `2026-08-30T00:54:23Z` 發布為 Stable；狀態為 `draft=false`、`prerelease=false`：

```text
https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.3
```

- 9 個公開 Assets 已由匿名 URL 重新下載，三個 Binary 的大小與 SHA-256、總表及個別 checksum 全數通過。
- `fabdev-app-v1.json` 與 `fabdev-stable-v1.json` 逐位元一致；內容為 Stable `0.1.3`、Agent Protocol 32、`requiresFullInstaller=true`，兩個 App artifact 的 `signature` 均為 `null`。
- 遠端 annotated `v0.1.3` Tag 的 peeled Commit、`main` 與 `origin/main` 均為 `1d6625d42e16e65e2b188a5da2c4c4774f784f74`，沒有移動或重用 Tag。
- Release 只有預期的 Community DMG、Windows Setup、Connect、Checksum 與兩份 Manifest，沒有 Actions 暫存 Artifact、Log、內部 Runtime 開發包或客戶資料。
- 發布後已由 Windows 封裝版 App 完成 `0.1.2 → 0.1.3` Stable 線上更新；下載檔 SHA-256 與公開 Asset 一致，安全 Quit 會先結束 Desktop、Agent、Nginx 與 PHP，再開啟完整 Setup。

### 9.3 `v0.1.11` Windows Stable Publish 執行結果

Repository Owner 明確核准後，Commit `83f2ba9d88bed940000aaefb68a81de61b1b315e`、annotated Tag `v0.1.11` 與 Windows-only Draft Release 已建立，Windows x64 Workflow 與 Draft Release Workflow 全數通過。16 個 Draft Assets 重新下載後通過大小、總表、個別 SHA-256、Manifest、Runtime Catalog 與 Archive 完整性驗證。

```text
https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.11
```

- Release 已發布為 `draft=false`、`prerelease=false` 的最新 Stable；未登入頁面回傳 HTTP 200。
- 公開 Stable Manifest 與 Runtime Catalog 回傳 HTTP 200，分別固定為 App `0.1.11`／Agent Protocol 36，以及 Runtime Catalog sequence 5／minimum App `0.1.11`。
- 公開 Windows Setup 為 49,305,659 bytes，SHA-256 `3c12f1b24ffbd7675bc325b87c41f20459924a1ba14e6e3f58e9a41cbfb0c3ee`；匿名完整下載與兩個 8 MiB Range `206` 均通過。
- Windows VM 以 Tag 內相同的 `fabdev-updater` 程式碼完成公開 Feed 版本判斷、四路分段下載、整包 SHA-256 與 pending installer 驗證；本機候選的 `/UPDATE /P /R` 原地覆蓋、App 自動重啟、資料保留與 `demo.test` HTTP 200 已先行通過。
- 這是 Windows x64 Unsigned Community Release；Windows 11 ARM x64 相容模式與 GitHub native x64 runner 已驗證，實體 Windows x64、SmartScreen 信譽及 IIS／Herd 共存仍列為已知邊界。

### 9.4 `v0.1.12` Windows PHP Runtime Stable Publish 執行結果

Repository Owner 明確核准後，Commit `9c86342dd81e006991bae49b612cac32dc1beb0d`、annotated Tag `v0.1.12` 與 Windows-only Draft Release 已建立。GitHub Actions Run `33389051643` 全數通過，20 個 Draft Assets 約 321 MiB；全部重新下載後通過總表、八份個別 SHA-256、App Manifest、Runtime Catalog sequence 6 與六個 Runtime Archive 驗證。

```text
https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.12
```

- Release 已發布為 `draft=false`、`prerelease=false` 的 Latest Stable；發布後沒有殘留 Draft Release。
- 公開 Stable Manifest 與 Runtime Catalog 固定為 App `0.1.12`／Agent Protocol 36，以及 Catalog sequence 6／minimum App `0.1.12`；匿名下載與 Draft 驗收檔逐位元一致。
- 公開 Windows Setup 為 49,305,664 bytes，SHA-256 `0287677c041ed4556db6d93cab99777d90aa2f0baecfec4fd5aa7a65d7a63173`；Release 頁、Setup、PHP 7.4.33 與 PHP 8.2.33 端點的匿名 Range 請求均通過。
- Windows VM 由 `0.1.11` 使用 `/UPDATE /P /R` 原地更新至 `0.1.12` 並自動重新啟動；Site、全域 PHP 與設定雜湊保留，Agent `0.1.12`、Protocol 36 與 `demo.test` HTTP 200 通過。
- Publish 後在 VM 依序移除 PHP 7.4.33／8.2.33，再由公開 Catalog 重新下載安裝；兩版 Archive 大小與 SHA-256、CLI、`mysqli`、`pdo_mysql`、移除標記清除與最後恢復 PHP 8.2 均通過。

### 9.5 `v0.1.20` 跨平台 Stable Publish 執行結果

Repository Owner 明確核准後，GitHub Release `381210149` 已於 `2026-09-02T22:32:33Z`，即 2026-09-03 06:32:33（Asia/Taipei, UTC+8）發布為 Stable；狀態為 `draft=false`、`prerelease=false`，並成為 Latest Stable：

```text
https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.20
```

- Release 保留補齊驗證通過的 30 個 Windows x64／macOS ARM64 Assets，Release Notes 的 Publish 核准項目已勾選。
- 未登入 Release 頁面、Latest `fabdev-stable-v1.json` 與 `fabdev-runtime-v1.json` 均回傳 HTTP 200。
- Stable Manifest 為 App `0.1.20`、Agent Protocol 36，包含 macOS ARM64 DMG 與 Windows x64 Setup；Runtime Catalog sequence 14、minimum App `0.1.20`，包含 Windows 6＋macOS 4 共 10 個 Runtime。
- Windows Setup SHA-256 維持 `0344df9ae72aa2dcb306510e137c069e3e213ca50deca9ebc28b4bd5b733fbc7`；macOS DMG SHA-256 維持 `2a8574b94193cbee6711222d529976ca77981c3ac37e49dd417b41e8aec44c87`。
- 本次文件收尾只驗證公開頁面與兩份小型 Manifest，未重新下載 685 MB 的完整 Release 集合；大型 Assets 的逐檔大小、SHA-256 與 Archive 驗證沿用 Publish 前 CI 最後 Gate 的結果。

### 9.6 `v0.1.21` App-only Stable Publish 與同版 macOS 補齊

Repository Owner 明確核准後，GitHub Release `381793140` 已於 `2026-09-03T06:47:20Z`，即 2026-09-03 14:47:20（Asia/Taipei, UTC+8）發布為 Stable，並成為 Latest：

```text
https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.21
```

- Annotated Tag `v0.1.21`、`main` 與 `origin/main` 均固定在 Commit `ac1c32ab37ceaab441c96fe4973b066379597232`，四個版本來源維持 `0.1.21`。
- 初次 Windows-only Draft／Publish 含 7 個 App-only Assets；後續依 Repository Owner 明確「不進版」補齊授權，在相同 Tag 程式碼建立 macOS ARM64 DMG。沒有建立新版本或新 Tag，Windows Setup、Connect 與其個別 checksum 未重建、未覆蓋。
- 補齊後共有 9 個實際上傳 Assets：macOS DMG、Windows Setup、Connect、三份個別 `.sha256`、`SHA256SUMS`、App Manifest 與 Stable Manifest；不含 Runtime Catalog、線上 Runtime Package 或 `.tar.gz`。GitHub 頁面另顯示的兩個 Source code 壓縮檔為平台自動產生，不計入 Release Asset API 的 9 項。
- 9 個 Assets 已從公開 URL 全部重新下載並與本次產物逐位元一致；`SHA256SUMS` 與三份個別 checksum 全數通過。Windows Setup 為 49,382,713 bytes、SHA-256 `ff5d5f82085d3e10fbd1cc7ed1ae9c6bf018005c832aa8810d2e22d3a4a8bf34`；macOS DMG 為 99,977,611 bytes、SHA-256 `299c7b9957104d7e935dcd66210495fb05006163eb92a8b3138fdabe84bd9d56`；Connect 為 749,568 bytes、SHA-256 `1f3eeee8ccf4c667eba1f5b041132c144e311b4392faa8361740a42d8c77be56`。
- `fabdev-app-v1.json` 與 `fabdev-stable-v1.json` 皆為 1,420 bytes、逐位元一致，SHA-256 `59337b58be3b9241e494435b0e32ad5c73d45be027ccf8cf520cc12154566d6c`；內容為 App `0.1.21`、Agent Protocol 37、`requiresFullInstaller=true`，並只列出 macOS ARM64 與 Windows x64 兩個 Installer。`publishedAt` 保持初次 Windows Draft 的 `2026-09-03T06:29:14Z`。
- 公開 DMG 通過 Disk Image checksum；28 個內層檔案 checksum、App／Build `0.1.21`、ARM64 Desktop／Agent／CLI 與 `Signature=adhoc` 均通過。沒有加入 Apple Developer ID、notarization、stapling、Hardened Runtime、簽章憑證或 CI Secret。
- 完整 `pnpm test` 與 `pnpm lint` 通過。安裝與更新程序沒有改變，依既有驗收沿用規則未重跑 macOS／Windows 安裝、啟動與移除人工流程。

### 9.7 `v0.1.26` Windows-first Stable Publish 與同版 macOS 補齊

Repository Owner 核准後，GitHub Release `392254189` 已於 `2026-09-20T01:02:07Z`，即 2026-09-20 09:02:07（Asia/Taipei，UTC+8）先發布 Windows-first Stable；其後依明確重新打包與補齊授權加入同版 macOS ARM64 Community DMG：

```text
https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.26
```

- Annotated Tag `v0.1.26` 的 Tag Object `f9684c288b3a36afa53543a7e30b4ec06c6fe71a` 固定指向 Commit `76d6c2d50561d29fcc95e00e27c17187731b757a`；macOS 建置使用該 Commit 的隔離 detached worktree，沒有修改程式碼、共用設定、版本或 Tag。
- macOS bundled Runtime manifest、descriptor 與封裝腳本相較上一個已驗證 macOS Stable `v0.1.25` 未變；dnsmasq 2.93、Nginx 1.30.4、PHP 7.4.33 與 PHP 8.2.33 Archive 已與公開 `v0.1.25` DMG 包內內容逐位元比對，確認可重用。
- 完整 `pnpm test` 通過 Desktop 100、Release 規則 20、Rust 298 與 macOS Helper 9 項測試，另有 7 項外部環境測試維持 ignored；`pnpm lint`、rustfmt、Clippy、Swift lint 與 `git diff --check` 通過。
- macOS DMG 為 100,053,655 bytes、SHA-256 `16218fb8309b35767714222332314f57e8d3934b9933438e287ef8a8b9572ef2`；`hdiutil verify`、外部與內部 checksum、App／CLI `0.1.26`、ad-hoc codesign、Desktop／Agent／CLI／Helper ARM64、Runtime descriptor、Archive 一致性與無 Homebrew 執行期依賴均通過。
- 上傳只新增 macOS DMG 與其個別 checksum，並替換跨平台 `SHA256SUMS`、`fabdev-app-v1.json`、`fabdev-stable-v1.json` 與 Release Notes。Windows Setup、fabDev Connect 與其個別 checksum 的 Asset ID、大小及 digest 均未改變；Release ID、Tag、Commit、`published_at=2026-09-20T01:02:07Z` 與 Manifest `publishedAt=2026-09-19T23:30:18Z` 亦保持不變。
- 補齊後共有 9 個 App-only Assets、150,349,524 bytes；Windows Setup 為 49,542,815 bytes、SHA-256 `3d15ddbd9475cdd30758f01de33b54e02d212aa0888110a834dbf2acb59f5303`，fabDev Connect 為 749,568 bytes、SHA-256 `fed39c5930c32ed6ca48b4e9a6308553952ad43eb86648b4d119d578d1fff8dd`。`SHA256SUMS` SHA-256 為 `f81350d77103882862efb508577e04e61942315df03e20214dbaebd204455bfb`。
- `fabdev-app-v1.json` 與 `fabdev-stable-v1.json` 皆為 1,421 bytes、逐位元一致，SHA-256 `a044ee976c0ea43256da0615eebca3668c653ee823844f1657d56bf63f3f9922`；內容為 App `0.1.26`、Agent Protocol 40、`requiresFullInstaller=true`，並同時且只列出 Windows x64 與 macOS ARM64 Installer。
- 9 個 Assets 已從未登入公開 URL 全部重新下載並與上傳集合逐位元一致；GitHub size／digest、總表、三份個別 checksum、Latest Manifest、Release 頁 HTTP 200 與兩平台 Installer Range HTTP 206 均通過。Release 未包含線上 Runtime Catalog、Package 或 Archive，目前沒有殘留 Draft Release。
- 安裝與更新程序沒有改變，依既有驗收沿用規則不重跑 macOS／Windows 安裝、啟動、更新與移除人工流程。

### 9.8 `v0.1.27` Windows-first Stable Publish 與同版 macOS 補齊

Repository Owner 核准後，Release ID `395300351` 於 `2026-09-24T03:50:50Z`，即 2026-09-24 11:50:50（Asia/Taipei，UTC+8）先發布 Windows-first Stable，後續依補齊 macOS 與打包指示加入同版 ARM64 Community DMG：

```text
https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.27
```

- Annotated Tag Object `6cd0b877ae200e13840c91937c63c04f7f338597` 固定指向 Commit `3faf3607e68eede8ceef6e811680d0fb4fb1f349`。macOS 建置使用該 Commit 的隔離 detached worktree，沒有修改程式碼、版本或 Tag。
- macOS bundled Runtime manifest、descriptor 與封裝腳本相較已驗證的 `v0.1.26` 未變；四個 Runtime Archive 已與公開 `v0.1.26` DMG 逐位元比對並重用，沒有重建線上 Runtime Package 或 Catalog。完整 `pnpm test`、`pnpm lint` 與 `git diff --check` 通過。
- macOS DMG 為 100,064,230 bytes，SHA-256 `637b3b42d830747e05cca8a045b16e34311325b5f1ba86e360cbc582ba6bcf68`；`hdiutil verify`、28 項內部 checksum、App／CLI `0.1.27`、App／CLI／Helper ad-hoc codesign、主要 Binary ARM64 架構及 Runtime Archive 一致性均通過。
- 上傳只新增 DMG 與其個別 checksum，並替換 `SHA256SUMS`、App／Stable Manifest 與 Release Notes。Windows Setup、Connect 及其個別 checksum 的 Asset ID、大小、digest 均未變；Release ID、Tag、Commit、`published_at` 與 Manifest `publishedAt=2026-09-24T03:28:16Z` 保持不變。
- 最終 9 個 App-only Assets 共 150,370,187 bytes。Windows Setup 為 49,552,903 bytes、SHA-256 `ea809cd521e614282d02c7d407570f71029ee9c0ca6436e3d3f8f47a3e3c975e`；Connect 為 749,568 bytes、SHA-256 `32b97ddd35b800ec27f120601bd9b436b42ef034b47cb137d7defec0afd3459c`。跨平台 `SHA256SUMS` SHA-256 為 `57a831941239e3bdf736a0547980df66797945f609ae5ea4f35eaebb7db4ee2c`；兩份逐位元相同的 Manifest SHA-256 為 `50075f4383673165924d94203124bb030f21fd97e0ffee31bde39c58961a5f23`，同時且只列 Windows x64 與 macOS ARM64 Installer。
- 全部 9 個 Assets 已從未登入公開 URL 重新下載並與上傳集合逐位元一致；GitHub size／digest、總表、三份個別 checksum、Latest Manifest、Release 頁 HTTP 200 與兩平台 Installer Range HTTP 206 均通過。安裝、啟動、更新與移除人工驗收依未變的既有程序結果沿用，由 Repository Owner 執行。

### 9.9 `v0.1.30` Windows-first Stable Publish

Repository Owner 回報 Windows 候選測試通過並明確核准發布後，Release ID `409718160` 於 `2026-10-11T14:34:52Z`，即 2026-10-11 22:34:52（Asia/Taipei，UTC+8）Publish 為 Latest Stable：

```text
https://github.com/JimmyWon1028/fabdev/releases/tag/v0.1.30
```

- Annotated Tag Object `20c2214220edf290fb42509dfa4191da2a196c6b` 固定指向 Commit `199de77179fb6589d4147017c4dbf9ea55c98e2f`，App `0.1.30`／Agent Protocol `44`。直接使用單次 Windows 候選 CI `38145308337` 已通過實機 Gate 的 Binary，未重建候選或移動 Tag。
- Windows-first Publish 當時只先提供 Windows 11 x64 Installer 與 fabDev Connect，尚未補入 macOS。當時 7 個 App-only Assets 共 50,699,626 bytes；Installer 為 49,949,738 bytes、SHA-256 `bd976db378981a2b49232f74623fd8ab74437815e76e141731cb9d78314f267f`，Connect 為 747,520 bytes、SHA-256 `65a905e87537eda345c3870b156611fc9df707b456a9fd93244ab9998ceef5fb`。
- App／Stable Manifest 各為 968 bytes、逐位元一致，SHA-256 為 `1193e8c7556f950cd93027a8579c58f00cd538a406514584adb026e35d0aeb70`，只列 Windows x64 Installer；固定 `publishedAt=2026-10-11T14:27:27Z` 保持不變。macOS App 在 Latest Manifest 缺少對應 Installer 的期間可能回報更新檢查錯誤。
- Draft 及 Publish 後均完成全部 7 個 Assets 下載驗證；公開驗證使用未登入 URL，GitHub digest、大小、逐位元、個別與總 SHA-256、兩份 Manifest 及 Latest Manifest 一致性均通過。Latest Release／Manifest 回應 HTTP 200，Installer Range 回應 HTTP 206。Publish 前後 Release ID、Tag、Commit 與全部 Asset ID／大小／digest 均未變。
- NSIS 內容完整性、Installer／內部 Desktop 實際版本、Desktop／Agent／Helper／Connect x64 架構及 bundled Runtime manifest 已驗證。安裝／移除程序未變，沿用既有人工驗收；Windows-first Publish 當時未打包 macOS，亦未重建或發布線上 Runtime Package／Catalog。

### 9.10 `v0.1.30` macOS ARM64 同版補發布

- Repository Owner 要求發布 macOS 並明確授權「重新打包」。從 Annotated Tag `v0.1.30` 的 Commit `199de77179fb6589d4147017c4dbf9ea55c98e2f` 建立隔離 detached worktree，未修改程式碼、版本或 Tag。
- Bundled Runtime manifest、descriptor 模板、建置及封裝腳本相較 `v0.1.29` 未變。前版公開 DMG 的 GitHub digest 與 SHA-256 通過；dnsmasq 2.93、Nginx 1.30.4、PHP 7.4.33／8.2.33 的 descriptor SHA-256、大小及 Archive 均與該 DMG 逐位元一致，直接重用，未重新編譯 Runtime。
- 固定 Tag 的完整測試通過 Desktop 171、Release 21、Rust 342、macOS Helper 10 項，共 544 項，7 項 Rust 維持 ignored；`pnpm lint`、`git diff --check` 及原始碼無差異檢查通過。首次建置缺少 SDK headers，明確指定既有 macOS 13.0 契約、Xcode SDK／clang 後建置成功，未改原始碼或封裝設定。
- DMG 為 100,649,205 bytes，SHA-256 `ef7828793de64c48e408255984a068ebf225432faa745e21a7b958aeaca62759`。`hdiutil verify`、全部內部 checksum、App／CLI／Agent `0.1.30`、Desktop／Agent／CLI／Helper ARM64／macOS 13.0 相容性及 ad-hoc codesign 均通過，四份 bundled Runtime 與前版一致。
- 補版只新增 DMG 與個別 checksum，替換 `SHA256SUMS`、App／Stable Manifest 並更新 Release Notes。Windows Setup／Connect 及其個別 checksum 的 Asset ID／大小／digest 未變；Release ID `409718160`、Tag／Commit、GitHub `published_at=2026-10-11T14:34:52Z` 與 Manifest `publishedAt=2026-10-11T14:27:27Z` 均保持不變。
- 9 個 App-only Assets 共 151,349,949 bytes，已從未登入公開 URL 全部重新下載，逐位元、GitHub digest／大小、三份個別及總 SHA-256 全部通過。App／Stable Manifest 各為 1,421 bytes，逐位元相同，SHA-256 `bf1e7f75082ff949625ab3a178bfa62ad5f2617de9acee46b3dc8ee7b4df8e48`，同時且只列 Windows x64 與 macOS ARM64 Installer。Latest Release、Latest Manifest 與 DMG 均回應 HTTP 200。安裝／更新／移除程序未變，沿用既有人工驗收；未處理線上 Runtime Package／Catalog。

### 9.11 `v0.1.31` Windows-first Stable Publish

- Repository Owner 確認 Windows 候選 Gate 通過後，明確要求 Publish。沿用單次 CI Run `38400023307` 已測試的 Installer／Connect，未重新建置 Binary。
- Annotated Tag `v0.1.31` 的 Tag Object 為 `64843c36ccfd85f9be35dbe9764a356a3dd9399b`，固定指向候選 Commit `827c6d371d9afe7250290c00ee331f6076a75339`；App `0.1.31`，Agent Protocol `44`。
- Release ID `411755050` 於 `2026-10-13T14:19:20Z`（Asia/Taipei 2026-10-13 22:19:20）Publish 為 Latest Stable。7 個 App-only Assets 共 50,711,357 bytes，Draft 與 Publish 後均已重新下載驗證；Publish 後全部從未登入公開 URL 取得，大小、GitHub digest、逐位元、個別與總 SHA-256、兩份 Manifest 與 Latest Manifest 一致性均通過。
- Windows Installer 為 49,961,469 bytes，SHA-256 `ef6f86ce1277a9762057efafb678b66ef341ac4b888645be3bd0e5208704ae0e`；Connect 為 747,520 bytes，SHA-256 `f6808bb01999b92f379484d7644d99128054444224abe7521dc6ee793253b37e`。Manifest 固定 `publishedAt=2026-10-13T14:10:47Z`，兩份均為 968 bytes、SHA-256 `ca4d07194221fddbaf0f76819f6ae2cb14d1e645fb60d82c9feaf9841bd8df96`。
- Release 公開頁面、Latest Manifest 與全部 Asset 下載均為 HTTP 200；Release ID、Tag／Commit、Asset ID／大小／digest 在 Publish 前後一致。沒有殘留 Draft Release。
- Windows-first Publish 當時只先提供 Windows x64，當時尚未補入同版 macOS Asset，最新可用 macOS DMG 為 `0.1.30`；之後已依第 9.12 節完成同版 macOS 補齊。線上 Runtime Package 與 Catalog 均未改變。

### 9.12 `v0.1.31` macOS ARM64 同版補發布

- Repository Owner 於 2026-10-14 明確授權重新打包並補發布；使用既有 Tag 的相同 Commit `827c6d371d9afe7250290c00ee331f6076a75339`，原始碼與工作樹保持乾淨，未進版或移動 Tag。
- Bundled Runtime 內容與封裝契約相較 `v0.1.30` 未變，四份 Archive 的 descriptor SHA-256、大小及與前版 DMG 的逐位元比對均通過，直接重用。固定 Tag 完整測試 544 項、lint、Disk Image、28 個內部 checksum、App／CLI／Agent 版本、主要 Binary ARM64／macOS 13.0、ad-hoc 簽章與 Runtime 一致性均通過。
- macOS DMG 為 100,639,401 bytes，SHA-256 `b3133c04a80df8fa7683be436efe508bcd3240d64158afd33d3060cd67d2bf9d`。補版只新增 DMG 與個別 checksum，替換三份跨平台共用檔並更新 Notes；既有 Windows Binary 與個別 checksum 的 Asset ID／大小／digest 均未改變。
- Release ID `411755050`、Tag／Commit、GitHub `published_at=2026-10-13T14:19:20Z`、Manifest `publishedAt=2026-10-13T14:10:47Z` 均保留原值。全部 9 個 App-only Assets 共 151,351,876 bytes，已由未登入公開 URL 下載並通過 GitHub digest、大小、逐位元、個別與總 SHA-256、兩份 Manifest 一致性與平台邊界檢查。
- 兩份 Manifest 均為 1,421 bytes、SHA-256 `e7a2d62ecfa9a00bd2f2888c29974f868881a6a8a722dad4810f808f67f1ef9a`，同時且只列 Windows x64 與 macOS ARM64 Installer。Latest Release／Manifest 為 HTTP 200，macOS DMG Range 為 HTTP 206；無殘留 Draft Release。未修改安裝／更新流程、線上 Runtime Package 或 Catalog。

### 9.13 `v0.1.32` Connect 下載附件撤下

- Windows 0.1.32 的 Sites 分享入口與 CLI 分享命令已移除，Agent 固定拒絕 `StartLanShare`。已下載的 Windows Installer SHA-256 與公開 Asset 一致，解包確認沒有 Connect.exe，實際 Agent Binary 包含停用回應；未另做 Windows 實機啟動驗收。
- 依 Repository Owner 指出的「Release 還提供 Connect.exe」，只撤下該版獨立 Connect.exe 與其個別 checksum，更新 `SHA256SUMS` 與 Release Notes。未重建或替換 Windows Installer／macOS DMG，兩份 Manifest 的位元組與 Asset ID 不變，版本、Tag／Commit、Release ID 及固定時間不變。舊版 Release 與 Runtime catalog-v5 不變。
- 最終 7 個 App-only Assets 共 167,216,189 bytes，全部從未登入公開 URL 重新下載，GitHub 大小／digest、逐位元、兩份個別與總 checksum、兩份 Manifest 一致性及平台清單通過；兩個 Connect 下載 URL 均為 HTTP 404。
- 發布流程的停用修正、回歸測試與相關文件納入隔離的 `codex/retire-connect-distribution` 分支；Repository Owner 後續明確授權提交並推送，仍不更新本機 App／Runtime／設定或服務。

## 10. 撤回與回復

發布後發現問題時：

1. 立即在 Release Notes 標示已知問題，停止把該版本列為建議下載。
2. 保留問題版本的稽核紀錄；不能假設刪除後外部副本也消失。
3. 下載頁恢復顯示上一個已驗證版本，或暫停 Stable 固定 Manifest。
4. 不覆蓋問題版本的 Assets 或移動原 Tag。
5. 修正後增加 Patch 版本，重新走完整 Draft 與驗收流程。

P0 不做自動降版。已安裝使用者依 Release Notes 人工下載上一個完整安裝包；Sites、SQLite、Runtime、`php.ini` 與 MariaDB 資料仍必須保留。

## 11. Release Notes 最低內容

每份公開 Release Notes 至少包含：

- fabDev 版本與發布日期。
- 支援的 OS／Architecture。
- 新功能、修正及已知限制。
- `Unsigned Community Build` 警告。
- SHA-256 驗證方式。
- macOS Gatekeeper／Windows SmartScreen 操作說明連結。
- 覆蓋更新前 Quit fabDev 的提醒。
- 使用者資料、Site、Runtime 與 MariaDB 保留政策。
- 安全問題使用 Private Vulnerability Reporting 的連結。

## 12. P0 驗收條件

P0 發布基礎需依序完成：

- [x] Public Repository 與公開安全回報管道。
- [x] Release Asset、版本、Channel、Manifest、Draft、Publish 與回復契約。
- [x] 產生 Release Manifest 與 Checksum 的可重現腳本。
- [x] 建立只接受手動雙重確認、只會產生 Draft、不會自動 Publish 的 GitHub Actions Release workflow，並以 `v0.1.0`、`v0.1.1`、`v0.1.2` 與 `v0.1.3` 實際執行候選版流程。
- [x] 在恢復至 fabDev 未安裝基線的 Mac 完成 `v0.1.1` Community DMG 首次安裝、覆蓋更新與完整移除驗收；原三項阻擋問題均通過回歸。
- [x] 在乾淨 Windows 資料基線完成 x64 NSIS 首次安裝、覆蓋更新與移除驗收；本次環境為 Parallels Windows 11 ARM 的 x64 模擬層，實體 Windows x64 仍列為後續邊界。
- [x] 建立第一個 `v0.1.0` Draft Release，並從 GitHub 重新下載 9 個 Assets 驗證大小、Manifest 與 SHA-256。
- [x] 建立 `v0.1.1` Draft Release，並從 GitHub 重新下載 9 個 Assets 驗證大小、Manifest、SHA-256 與 DMG 內容。
- [x] Repository Owner 已明確核准 `v0.1.1` Stable Publish。
- [x] Publish `v0.1.1`，並以未登入公開 URL 重新下載 9 個 Assets，完成大小、SHA-256、Manifest、Draft 位元組與固定 Tag 驗證。
- [x] 建立 `v0.1.3` Draft、完成 macOS／Windows 覆蓋與資料保留驗收，並由 Repository Owner 明確核准 Stable Publish。
- [x] Publish `v0.1.3`，完成 9 個公開 Assets、Stable／App Manifest、匿名下載、固定 Tag 與 Windows App 內 `0.1.2 → 0.1.3` 更新驗收。
- [x] Publish Windows-only `v0.1.11`，完成 16 個公開 Assets、App／Runtime Manifest、匿名完整下載、Range 分段與 Windows VM 原生 Updater 驗收。
- [x] Publish Windows-only `v0.1.12`，完成 20 個公開 Assets、PHP 7.4／8.2／8.4 Runtime Catalog、匿名下載，以及 Windows VM 的 PHP 7.4／8.2 移除後公開線上重裝驗收。

`v0.1.12` 是目前可供公開下載的 Windows x64 正式 Stable Release；P0 公開發布基礎、P1 App 內更新，以及 Windows x64 的 P2 PHP／MariaDB／Node.js Runtime Catalog 與線上下載均已完成。macOS 發布流程與正式發布者簽章依目前範圍保留後續處理。
