# WSLC 容器映像建置指南（給 AI Agents）

> 文件用途：提供 Codex、OpenCode、Claude Code、Gemini CLI、Copilot 或其他程式代理，在 Windows 10／WSL 2 環境中使用 `wslc.exe` 建立、執行與驗證 Linux 容器映像。
>
> 文件版本：1.0  
> 更新日期：2026-07-13  
> 適用狀態：WSL Containers（WSLC）Public Preview

---

## 1. 任務目標

代理接到「使用 WSLC 建立 Docker image／容器映像」的任務時，應完成以下工作：

1. 檢查 WSL 與 `wslc.exe` 是否可用。
2. 分析專案語言、啟動命令、依賴與服務連接埠。
3. 建立或修正 `Containerfile`。
4. 建立 `.containerignore`，避免加入不必要或敏感檔案。
5. 使用 `wslc build` 建立映像。
6. 使用 `wslc run` 啟動測試容器。
7. 以日誌、程序退出碼及應用程式健康檢查驗證結果。
8. 清理測試容器，但除非使用者要求，不刪除建好的映像。
9. 更新專案文件並輸出可重現的指令與驗收結果。

---

## 2. 核心概念

`wslc.exe` 是 WSL 內建的 Linux 容器 CLI，可用來：

- 建立容器映像
- Pull／Push 映像
- 啟動、停止與檢查容器
- 發布連接埠
- 掛載 Volume
- 查看日誌與資源使用量
- 執行容器內命令

WSLC 的指令風格與 Docker CLI 類似，但仍是預覽功能。

### 代理必須遵守

- 不可假設所有 Docker CLI 參數都被 WSLC 完整支援。
- 使用不熟悉的參數前，先執行：

```powershell
wslc <command> --help
```

例如：

```powershell
wslc build --help
wslc run --help
wslc image --help
wslc container --help
```

- 優先使用 Microsoft 官方文件已確認的基本指令。
- 發生錯誤時，不可只重複執行；應讀取錯誤輸出、容器日誌與 inspect 結果後再修正。

---

## 3. Windows 10 前置條件

建議環境：

- Windows 10 22H2，64 位元
- WSL 2
- BIOS／UEFI 已開啟 CPU 虛擬化
- PowerShell
- 可連線至使用的容器 Registry
- 專案最好位於 WSL Linux 檔案系統

### 3.1 檢查 Windows 與 WSL

在 PowerShell 執行：

```powershell
winver
wsl --status
wsl --version
wsl --list --verbose
```

預期至少有一個 WSL 2 發行版：

```text
NAME       STATE       VERSION
Ubuntu     Stopped     2
```

若發行版仍為 WSL 1：

```powershell
wsl --set-version Ubuntu 2
wsl --set-default-version 2
```

### 3.2 更新 WSL

先嘗試：

```powershell
wsl --update
wsl --shutdown
```

檢查 WSLC：

```powershell
wslc version
```

若系統找不到 `wslc.exe`，而目前 WSLC 仍位於預覽版，執行：

```powershell
wsl --update --pre-release
wsl --shutdown
```

重新開啟 PowerShell後再次檢查：

```powershell
wsl --version
wslc version
```

### 3.3 最小功能測試

```powershell
wslc run --rm hello-world
```

必須看到成功訊息，才能繼續專案映像建置。

---

## 4. Agent 工作規則

### 4.1 執行前

代理必須先讀取：

- `README.md`
- `package.json`、`pyproject.toml`、`requirements.txt`
- `Cargo.toml`
- `go.mod`
- `.csproj`／`.sln`
- 現有 `Dockerfile` 或 `Containerfile`
- `.env.example`
- 測試與啟動腳本

代理必須判斷：

- 應用程式語言與版本
- 建置命令
- 執行命令
- 容器內監聽位址
- 容器服務連接埠
- 是否需要資料庫、GPU、模型或外部服務
- 是否需要持久化目錄
- 是否包含不可放入映像的密鑰或資料

### 4.2 安全規則

禁止將以下內容複製進映像：

```text
.env
.env.*
*.pem
*.key
id_rsa
id_ed25519
credentials.json
secrets/
.git/
node_modules/
target/
dist/
build/
__pycache__/
.venv/
```

`.env.example` 可以保留，但不得含真實密鑰。

禁止在 `Containerfile` 中寫死：

- API Key
- 密碼
- Access Token
- 私鑰
- Registry 登入資訊
- 個人資料

秘密應於執行時透過環境變數或安全的秘密管理方式注入。

### 4.3 刪除規則

未獲使用者明確同意時：

- 不刪除專案檔案。
- 不執行大範圍映像清理。
- 不執行可能移除其他專案資源的 prune。
- 可停止及移除本次建立、且名稱明確的測試容器。
- 不移除最終交付映像。

---

## 5. 建議專案結構

```text
project/
├── Containerfile
├── .containerignore
├── README.md
├── AGENTS.md
├── src/
├── tests/
└── ...
```

使用 `Containerfile` 作為 WSLC 的標準建置檔案名稱。

若專案已有 Dockerfile，代理應先檢查目前 WSLC 版本的能力：

```powershell
wslc build --help
```

不要未經驗證就假設自訂建置檔參數與 Docker 完全相同。

---

## 6. 建立 `.containerignore`

建議內容：

```gitignore
.git
.gitignore
.env
.env.*
!.env.example

.vscode
.idea

node_modules
dist
build
coverage

.venv
venv
__pycache__
*.pyc
.pytest_cache

target

*.log
tmp
temp

secrets
*.pem
*.key
```

代理應依專案語言修改，不可直接排除程式執行真正需要的產物。

---

## 7. 最小 Nginx 範例

### 7.1 建立測試專案

PowerShell：

```powershell
New-Item -ItemType Directory -Force C:\wslc-agent-demo | Out-Null
Set-Location C:\wslc-agent-demo
```

建立 `index.html`：

```powershell
@'
<!doctype html>
<html lang="zh-TW">
<head>
  <meta charset="utf-8">
  <title>WSLC Agent Demo</title>
</head>
<body>
  <h1>WSLC image build succeeded</h1>
</body>
</html>
'@ | Set-Content -Encoding utf8 index.html
```

### 7.2 建立 `Containerfile`

```dockerfile
FROM docker.io/library/nginx:alpine

COPY index.html /usr/share/nginx/html/index.html

EXPOSE 80
```

### 7.3 建立 `.containerignore`

```gitignore
.git
.env
*.log
```

### 7.4 建立映像

```powershell
wslc build -t wslc-agent-demo:1.0 .
```

### 7.5 確認映像

```powershell
wslc image list
wslc image inspect wslc-agent-demo:1.0
```

### 7.6 啟動測試容器

```powershell
wslc run -d --rm `
  -p 8080:80 `
  --name wslc-agent-demo-test `
  wslc-agent-demo:1.0
```

### 7.7 驗收

```powershell
wslc container list
wslc container logs wslc-agent-demo-test
curl.exe --fail http://localhost:8080/
```

預期 HTTP 回應內包含：

```text
WSLC image build succeeded
```

也可確認 Linux 核心：

```powershell
wslc exec wslc-agent-demo-test uname
```

預期：

```text
Linux
```

### 7.8 停止測試容器

```powershell
wslc container stop wslc-agent-demo-test
```

因啟動時使用 `--rm`，容器停止後會自動移除。

---

## 8. 通用建置流程

代理應遵循以下順序。

### Phase 1：環境檢測

```powershell
wsl --version
wslc version
wslc run --rm hello-world
```

失敗時停止專案建置，先修正 WSL／WSLC 環境。

### Phase 2：靜態分析

確認：

```text
語言：
執行環境版本：
依賴安裝命令：
建置命令：
啟動命令：
容器連接埠：
健康檢查：
持久化路徑：
環境變數：
```

### Phase 3：Containerfile 建立

最小原則：

1. 使用明確的基礎映像版本。
2. 先複製 dependency manifest。
3. 先安裝依賴，再複製其他原始碼，以利用快取。
4. 不加入開發期垃圾檔。
5. 應用服務必須監聽 `0.0.0.0`，不可只監聽 `127.0.0.1`。
6. 使用 JSON array 形式的 `CMD` 或 `ENTRYPOINT`。
7. 正式映像避免以除錯模式啟動。
8. 能用非 root 使用者時，優先使用非 root。
9. 正式交付前評估 multi-stage build。
10. 不把秘密寫入映像層。

### Phase 4：建置

建議映像命名：

```text
<project-name>:dev
<project-name>:test
<project-name>:<semantic-version>
<registry>/<namespace>/<project-name>:<tag>
```

建置：

```powershell
wslc build -t <project-name>:dev .
```

### Phase 5：映像檢查

```powershell
wslc image list
wslc image inspect <project-name>:dev
```

確認：

- 映像存在
- Tag 正確
- 啟動命令正確
- 暴露連接埠正確
- 不包含明顯的秘密

### Phase 6：啟動

```powershell
wslc run -d --rm `
  -p <host-port>:<container-port> `
  --name <project-name>-smoke `
  <project-name>:dev
```

### Phase 7：驗證

```powershell
wslc container list
wslc container logs <project-name>-smoke
wslc container inspect <project-name>-smoke
```

Web 服務：

```powershell
curl.exe --fail http://localhost:<host-port>/health
```

沒有 `/health` 時，可測試 `/` 或專案既有 API。

CLI 工具：

```powershell
wslc run --rm <project-name>:dev --help
```

批次工作：

```powershell
wslc run --rm <project-name>:dev
$LASTEXITCODE
```

預期退出碼為 `0`。

### Phase 8：停止

```powershell
wslc container stop <project-name>-smoke
```

### Phase 9：記錄結果

代理必須記錄：

- 使用的 WSL 與 WSLC 版本
- 映像名稱與 Tag
- 建置指令
- 啟動指令
- 測試指令
- HTTP 狀態或程式退出碼
- 已知限制
- 尚未測試項目

---

## 9. 語言別 Containerfile 範本

### 9.1 Python

```dockerfile
FROM docker.io/library/python:3.12-slim

ENV PYTHONDONTWRITEBYTECODE=1 \
    PYTHONUNBUFFERED=1

WORKDIR /app

COPY requirements.txt .
RUN pip install --no-cache-dir -r requirements.txt

COPY . .

EXPOSE 8000

CMD ["python", "app.py"]
```

應用程式需監聽：

```python
host="0.0.0.0"
```

### 9.2 Node.js

```dockerfile
FROM docker.io/library/node:22-alpine

WORKDIR /app

COPY package.json package-lock.json ./
RUN npm ci --omit=dev

COPY . .

EXPOSE 3000

CMD ["npm", "start"]
```

服務需監聽：

```text
0.0.0.0:3000
```

### 9.3 Rust

```dockerfile
FROM docker.io/library/rust:1-bookworm AS builder

WORKDIR /src
COPY . .
RUN cargo build --release --locked

FROM docker.io/library/debian:bookworm-slim

RUN useradd --create-home --uid 10001 appuser

COPY --from=builder /src/target/release/myapp /usr/local/bin/myapp

USER appuser

ENTRYPOINT ["/usr/local/bin/myapp"]
```

代理必須把 `myapp` 改成實際 binary 名稱。

### 9.4 Go

```dockerfile
FROM docker.io/library/golang:1.24-alpine AS builder

WORKDIR /src

COPY go.mod go.sum ./
RUN go mod download

COPY . .
RUN CGO_ENABLED=0 go build -trimpath -ldflags="-s -w" -o /out/app ./cmd/app

FROM docker.io/library/alpine:latest

RUN adduser -D -u 10001 appuser

COPY --from=builder /out/app /usr/local/bin/app

USER appuser

ENTRYPOINT ["/usr/local/bin/app"]
```

### 9.5 ASP.NET Core

```dockerfile
FROM mcr.microsoft.com/dotnet/sdk:9.0 AS build

WORKDIR /src
COPY . .
RUN dotnet publish -c Release -o /out --no-self-contained

FROM mcr.microsoft.com/dotnet/aspnet:9.0

WORKDIR /app
COPY --from=build /out .

ENV ASPNETCORE_URLS=http://0.0.0.0:8080

EXPOSE 8080

ENTRYPOINT ["dotnet", "MyApp.dll"]
```

代理必須把 `MyApp.dll` 改成實際產物。

---

## 10. 常用 WSLC 指令

### 系統與說明

```powershell
wslc version
wslc --help
wslc build --help
wslc run --help
```

### 映像

```powershell
wslc image list
wslc image inspect <image>
wslc image prune
```

`image prune` 可能影響其他專案；未經許可不要執行。

### 容器

```powershell
wslc container list
wslc container list --all
wslc container inspect <container>
wslc container logs <container>
wslc container stop <container>
wslc container prune
```

`container prune` 可能移除其他專案的停止容器；未經許可不要執行。

### 容器內執行命令

```powershell
wslc exec <container> cat /etc/os-release
wslc exec <container> ps aux
wslc exec <container> sh
```

映像沒有 `sh` 時，依映像內容改用其他 shell。

### 資源資訊

```powershell
wslc stats
```

---

## 11. 效能與檔案位置

Microsoft 建議：使用 Linux 工具操作專案時，專案應放在 WSL Linux 檔案系統，而不是 Windows NTFS 路徑，以取得較好的檔案存取效能。

建議：

```text
/home/<user>/projects/<project>
```

Windows 可透過以下位置存取：

```text
\\wsl$\Ubuntu\home\<user>\projects\<project>
```

若代理目前在 `C:\` 專案工作，可先完成小型測試；若建置很慢或有大量小檔案，再建議把專案移至 WSL 檔案系統。

代理不得擅自搬移使用者專案。

---

## 12. 常見錯誤與處理

### 12.1 找不到 `wslc`

錯誤：

```text
wslc is not recognized
```

處理：

```powershell
wsl --update
wsl --shutdown
wslc version
```

仍找不到時：

```powershell
wsl --update --pre-release
wsl --shutdown
wslc version
```

### 12.2 `hello-world` 無法啟動

先收集：

```powershell
wsl --status
wsl --version
wsl --list --verbose
wslc version
```

檢查：

- WSL 2 是否可啟動
- BIOS 虛擬化是否開啟
- Windows 是否需要重新啟動
- Proxy／VPN／防火牆是否阻止 Registry
- 系統磁碟是否有空間

### 12.3 建置找不到 `Containerfile`

確認：

```powershell
Get-Location
Get-ChildItem -Force
```

必須在包含 `Containerfile` 的專案根目錄執行：

```powershell
wslc build -t <image>:<tag> .
```

### 12.4 `COPY` 找不到檔案

檢查：

- build context 是否為正確目錄
- `.containerignore` 是否誤排除
- 檔名大小寫
- Windows／Linux 路徑差異
- 檔案是否在 context 之外

不可使用 `COPY` 存取 build context 外的任意檔案。

### 12.5 容器啟動後立刻停止

執行：

```powershell
wslc container list --all
wslc container logs <container>
wslc container inspect <container>
```

常見原因：

- `CMD` 指向不存在的檔案
- dependency 未安裝
- 工作目錄錯誤
- 應用程式啟動即發生例外
- 缺少必要環境變數
- 使用 shell-form 導致訊號或參數問題

### 12.6 Windows 無法連到服務

檢查：

```powershell
wslc container list
wslc container logs <container>
curl.exe -v http://localhost:<host-port>/
```

確認：

- `-p host:container` 是否正確
- 應用程式是否監聽 `0.0.0.0`
- 容器內 port 是否正確
- Windows 端 port 是否已被占用
- 防火牆／VPN 是否干擾

檢查 Windows 連接埠：

```powershell
Get-NetTCPConnection -LocalPort <host-port> -ErrorAction SilentlyContinue
```

### 12.7 建置非常慢

檢查：

- 專案是否位於 NTFS 且含大量小檔案
- 是否把 `node_modules`、`.git`、`target` 等加入 context
- `.containerignore` 是否完整
- dependency manifest 是否先單獨 COPY
- 每次是否因程式碼小改動而重做全部依賴層

---

## 13. 驗收標準（Definition of Done）

只有全部符合，代理才可宣告完成：

- [ ] `wslc version` 成功。
- [ ] `Containerfile` 已建立或驗證。
- [ ] `.containerignore` 已建立或驗證。
- [ ] 無秘密被寫進 `Containerfile` 或 build context。
- [ ] `wslc build` 退出碼為 0。
- [ ] `wslc image list` 可看到正確映像與 Tag。
- [ ] 測試容器可正常啟動。
- [ ] `wslc container logs` 無未處理致命錯誤。
- [ ] Web/API 健康檢查成功，或 CLI／批次程式退出碼為 0。
- [ ] 測試容器已停止。
- [ ] 最終映像仍保留。
- [ ] README 或交付報告包含可重現指令。
- [ ] 已說明 WSLC 為預覽功能及任何已知限制。

---

## 14. Agent 最終回報格式

代理完成後，使用以下格式回報：

```markdown
## WSLC 建置結果

- 狀態：成功／部分成功／失敗
- WSL 版本：
- WSLC 版本：
- 映像：`<name>:<tag>`
- Containerfile：
- 容器名稱：
- Host port：
- Container port：

### 執行指令

```powershell
wslc build -t <name>:<tag> .
wslc run ...
```

### 驗證

- Build exit code：
- 容器狀態：
- 健康檢查：
- HTTP status：
- 測試結果：

### 已知限制

- ...

### 變更檔案

- `Containerfile`
- `.containerignore`
- `README.md`
```

代理不得只回報「已完成」，必須提供實際測試證據。

---

## 15. 可直接交給 Agent 的任務提示詞

```text
請使用專案根目錄的 WSLC_AGENT_GUIDE.md 作為強制執行規範。

目標：
使用 Windows WSL Containers（wslc.exe）為此專案建立可執行的 Linux 容器映像。

要求：
1. 先分析專案，不要直接猜測啟動命令。
2. 檢查 wsl、wslc 與 hello-world。
3. 建立或修正 Containerfile 與 .containerignore。
4. 禁止把 .env、Token、Key、私鑰或其他秘密加入映像。
5. 使用 wslc build 建置帶明確 Tag 的映像。
6. 使用 wslc run 啟動 smoke test。
7. 查看 logs、inspect，並執行實際健康檢查。
8. 測試失敗時自行診斷及修正，不要只重複同一命令。
9. 不可執行會影響其他專案的 prune 或大範圍刪除。
10. 完成後停止測試容器，但保留最終映像。
11. 更新 README，列出建置、執行、測試及停止指令。
12. 依指南的「Agent 最終回報格式」輸出證據。
```

---

## 16. 官方資料來源

- Microsoft Learn — WSL container overview  
  https://learn.microsoft.com/en-us/windows/wsl/wsl-container

- Microsoft Learn — Get started with WSL container  
  https://learn.microsoft.com/en-us/windows/wsl/tutorials/wsl-containers

- Microsoft WSL Releases  
  https://github.com/microsoft/WSL/releases

- Windows Command Line Blog — WSLC Public Preview  
  https://devblogs.microsoft.com/commandline/wsl-container-is-now-available-for-public-preview/

---

## 17. 維護提醒

WSLC 仍處於 Public Preview，未來 CLI 參數、預設網路、映像儲存及功能可能變更。

每次代理執行前至少確認：

```powershell
wslc version
wslc --help
wslc build --help
wslc run --help
```

當本指南與本機 CLI 輸出衝突時：

1. 以本機 `--help` 為執行依據。
2. 查閱最新版 Microsoft Learn。
3. 在交付報告記錄差異。
4. 不可靜默猜測或偽造成功結果。
