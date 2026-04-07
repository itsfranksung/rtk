# 雲端與基礎設施過濾器（cloud-filters）

## 概述

本能力域涵蓋 RTK 對雲端服務與基礎設施工具的輸出壓縮過濾，包含 AWS CLI、Docker、Docker Compose、kubectl、cURL、wget 及 PostgreSQL（psql）。所有過濾器位於 `src/cmds/cloud/` 模組下，透過 `src/main.rs` 中的 `Commands` 列舉路由。

每個過濾器遵循共通契約：執行底層指令、壓縮輸出、追蹤 token 節省量、傳播結束碼。當過濾失敗時，應回退至原始輸出（fallback pattern）。

---

## 業務規則

### BR-01：AWS CLI 過濾（`aws_cmd.rs`）

**路由**：`Commands::Aws { subcommand, args }` 接受任意 AWS 子服務與引數。

#### BR-01.1：專用過濾器路由

當子指令匹配以下組合時，應路由至對應的專用過濾函式：

| 子服務 | 操作 | 過濾函式 |
|--------|------|----------|
| `sts` | `get-caller-identity` | `filter_sts_identity` |
| `s3` | `ls` | `filter_s3_ls` |
| `s3` | `sync`, `cp` | `filter_s3_transfer` |
| `s3api` | `list-objects-v2` | `filter_s3_objects` |
| `ec2` | `describe-instances` | `filter_ec2_instances` |
| `ec2` | `describe-security-groups` | `filter_security_groups` |
| `ecs` | `list-services` | `filter_ecs_list_services` |
| `ecs` | `describe-services` | `filter_ecs_describe_services` |
| `ecs` | `describe-tasks` | `filter_ecs_tasks` |
| `eks` | `describe-cluster` | `filter_eks_cluster` |
| `rds` | `describe-db-instances` | `filter_rds_instances` |
| `cloudformation` | `list-stacks` | `filter_cfn_list_stacks` |
| `cloudformation` | `describe-stacks` | `filter_cfn_describe_stacks` |
| `cloudformation` | `describe-stack-events` | `filter_cfn_events` |
| `logs` | `get-log-events`, `filter-log-events` | `filter_logs_events` |
| `logs` | `get-query-results` | `filter_logs_query_results` |
| `lambda` | `list-functions` | `filter_lambda_list` |
| `lambda` | `get-function` | `filter_lambda_get` |
| `iam` | `list-roles` | `filter_iam_roles` |
| `iam` | `list-users` | `filter_iam_users` |
| `dynamodb` | `scan`, `query` | `filter_dynamodb_items` |
| `dynamodb` | `get-item` | `filter_dynamodb_get_item` |
| `sqs` | `receive-message` | `filter_sqs_messages` |
| `secretsmanager` | `get-secret-value` | `filter_secrets_get` |

當不匹配任何專用過濾器時，應走 `run_generic` 泛用路徑。

#### BR-01.2：JSON 輸出強制注入

- 對專用過濾器，應移除使用者提供的 `--output table` 或 `--output text`，強制替換為 `--output json`。
- 對泛用路徑（`run_generic`），僅當操作為結構化操作（`describe-*`、`list-*`、`get-*`、`scan`、`query`、`receive-message`）且使用者未指定 `--output` 時，應自動注入 `--output json`。
- 變異/傳輸操作（`s3 cp`、`s3 sync`）產生純文字進度，不得注入 `--output json`。

#### BR-01.3：項目截斷與 Tee 恢復

- 所有列表類過濾器使用 `MAX_ITEMS = 20` 常數作為截斷上限。
- 當項目數超過上限時，輸出末尾應附加 `... +N more <type>` 提示。
- 當截斷發生時，`FilterResult.truncated` 設為 true，共用執行器應透過 `force_tee_hint` 寫出完整原始輸出至暫存檔，供 LLM 恢復存取。

#### BR-01.4：各過濾器輸出格式

- **STS Identity**：`AWS: <Account> <Arn>`（單行）
- **S3 ls**：原始行保留，超過 30 項則截斷
- **S3 transfer**（sync/cp）：短於 10 行直接輸出；否則彙總為 `S3 transfer: N uploaded, M downloaded, ... K errors`，錯誤行原文保留（最多 10 行）
- **S3 objects**：`<Key> <human_bytes> <date>` 每行一物件
- **EC2 instances**：標頭 `EC2: N instances`，每行 `<id> <state> <type> <private_ip> pub:<public_ip> vpc:<vpc> subnet:<subnet> sg:[<groups>] (<name_tag>)`
- **EC2 security groups**：`<name> (<id>) ingress: <rules> | egress: <rules>`，規則格式 `<proto>/<port><-<source>`
- **ECS list-services**：ARN 縮短後逐行列出
- **ECS describe-services**：`<name> <status> <running>/<desired> (<launchType>)`
- **ECS describe-tasks**：`<task_id> <status> containers:[<name>:<status>(exit:<code>)] reason:<reason>`
- **EKS describe-cluster**：`<name> <status> k8s/<version> <endpoint>`（憑證資料刻意不讀取）
- **RDS instances**：`<id> <engine> <version> <class> <status> <endpoint>:<port>`
- **CloudFormation list-stacks**：`<name> <status> <date>`
- **CloudFormation describe-stacks**：`<name> <status> <date>`，附帶 `<key>=<value>` 輸出項
- **CloudFormation events**：彙總 `CloudFormation: N events (F failed, S successful)`，失敗事件含 `REASON:`
- **CloudWatch Logs events**：`<YYYY-MM-DD HH:MM:SS> <message>`，JSON 訊息壓縮為單行，上限 `MAX_LOG_EVENTS = 50`
- **CloudWatch Logs query results**：`Status: <status>`，每行 `<field>=<value>`，跳過 `@ptr` 欄位
- **Lambda list-functions**：`<name> <runtime> <memory>MB <timeout>s <state>`（環境變數刻意不讀取）
- **Lambda get-function**：單行摘要含 handler、修改日期，附帶 layers 資訊（Code.Location 刻意不讀取）
- **IAM list-roles**：`<name> <date> [<description>] assume:[<principals>]`，從 AssumeRolePolicyDocument 提取主體
- **IAM list-users**：`<name> created:<date>`
- **DynamoDB scan/query**：`Count: <count>/<scanned>`，含 ConsumedCapacity 與分頁狀態，每項 DynamoDB 型別包裝解開為純 JSON
- **DynamoDB get-item**：解開型別包裝後的單項 JSON
- **SQS receive-message**：`<id_short_8> <body_truncated_200>`（ReceiptHandle 刻意不讀取）
- **Secrets Manager get-secret-value**：`Name: <name>` + `Secret: <compact_json>`

#### BR-01.5：安全考量

以下欄位因含敏感或冗長無用資料，過濾器刻意不讀取：
- Lambda `Environment`（可能含密鑰）
- Lambda `Code.Location`（預簽署 URL）
- EKS `certificateAuthority`（base64 憑證，1000+ 字元）
- SQS `ReceiptHandle`（200+ 字元不透明字串）

#### BR-01.6：泛用路徑壓縮

當無專用過濾器時，應嘗試透過 `json_cmd::filter_json_string` 以深度 4 壓縮 JSON 結構。若非 JSON 則直接輸出原始內容。

---

### BR-02：Docker 過濾（`container.rs`）

**路由**：`Commands::Docker { command: DockerCommands }` 子指令列舉。

#### BR-02.1：docker ps

- 使用 `--format` 旗標取得結構化輸出：`{{.ID}}\t{{.Names}}\t{{.Status}}\t{{.Image}}\t{{.Ports}}`
- 無容器時輸出 `[docker] 0 containers`
- 有容器時輸出 `[docker] N containers:`，每行 `  <id_12> <name> (<short_image>) [<compact_ports>]`
- 映像名稱僅取最後一段（去除 registry 路徑）
- 最多顯示 15 個容器，超過則附加 `... +N more`

#### BR-02.2：docker images

- 使用 `--format` 旗標：`{{.Repository}}:{{.Tag}}\t{{.Size}}`
- 無映像時輸出 `[docker] 0 images`
- 有映像時輸出 `[docker] N images (<total_size>)`，計算總大小（GB/MB）
- 映像名稱超過 40 字元時截斷為 `...<last_37_chars>`
- 最多顯示 15 個映像，超過則附加 `... +N more`

#### BR-02.3：docker logs

- 自動附加 `--tail 100` 限制輸出量
- 容器名稱為必要引數，空白時印出用法提示
- 輸出透過 `log_cmd::run_stdin_str` 進行日誌去重分析
- 輸出前綴 `[docker] Logs for <container>:`

#### BR-02.4：連接埠壓縮（`compact_ports`）

- 空白連接埠回傳 `-`
- 從 Docker 連接埠格式（`0.0.0.0:8080->80/tcp`）提取主機連接埠號
- 三個以下直接以逗號分隔列出
- 超過三個截斷為 `<port1>, <port2>, ... +N`

#### BR-02.5：Docker 直通

未匹配子指令（`DockerCommands::Other`）應透過 `run_docker_passthrough` 直接執行，不過濾。

---

### BR-03：Docker Compose 過濾（`container.rs`）

**路由**：`DockerCommands::Compose { command: ComposeCommands }` 二級子指令。

#### BR-03.1：compose ps

- 使用 `--format` 旗標取得 `{{.Name}}\t{{.Image}}\t{{.Status}}\t{{.Ports}}`
- 無服務時輸出 `[compose] 0 services`
- 有服務時輸出 `[compose] N services:`，每行 `  <name> (<short_image>) <status> [<compact_ports>]`
- 最多顯示 20 個服務，超過則附加 `... +N more`

#### BR-03.2：compose logs

- 自動附加 `--tail 100`，可選指定服務名稱
- 空白輸出回傳 `[compose] No logs`
- 透過 `log_cmd::run_stdin_str` 去重分析
- 輸出前綴 `[compose] Logs:`

#### BR-03.3：compose build

- 可選指定服務名稱
- 從輸出中提取含 `Building` + `FINISHED` 的摘要行
- 收集 `[<service> <step>]` 格式中的唯一服務名稱
- 計算以 `=> ` 開頭的建置步驟數
- 輸出格式：`[compose] <summary_line>` + `Services: <list>` + `Steps: <count>`

#### BR-03.4：Compose 直通

未匹配子指令（`ComposeCommands::Other`）應透過 `run_compose_passthrough` 加上 `compose` 前綴直接執行。

---

### BR-04：kubectl 過濾（`container.rs`）

**路由**：`Commands::Kubectl { command: KubectlCommands }` 子指令列舉。

#### BR-04.1：kubectl pods

- 執行 `kubectl get pods -o json`，支援 `-n <namespace>` 與 `-A` 旗標
- 解析 JSON 後統計 running / pending / failed 數量與總重啟次數
- 輸出格式：`N pods: <running>, <pending> pending, <failed> [x], <restarts> restarts`
- Pending 或 Failed 的 Pod 列為 `[warn] Issues:`，最多 10 筆
- 偵測 CrashLoopBackOff 等容器等待狀態

#### BR-04.2：kubectl services

- 執行 `kubectl get services -o json`，支援 `-n` 與 `-A` 旗標
- 輸出格式：`N services:`，每行 `  <ns>/<name> <type> [<port_mappings>]`
- 當 port 與 targetPort 相同時顯示單一數字，不同時顯示 `<port>-><target>`
- 最多顯示 15 個服務

#### BR-04.3：kubectl logs

- Pod 名稱為必要引數，空白時印出用法提示
- 自動附加 `--tail 100`，支援額外引數（如 `-c <container>`）
- 透過 `log_cmd::run_stdin_str` 去重分析
- 輸出前綴 `Logs for <pod>:`

#### BR-04.4：kubectl JSON 解析失敗回退

當 JSON 解析失敗時，應於 stderr 印出 `[rtk] kubectl: JSON parse failed: <error>`，並回傳原始 stdout。

#### BR-04.5：kubectl 直通

未匹配子指令（`KubectlCommands::Other`）應透過 `run_kubectl_passthrough` 直接執行。

---

### BR-05：cURL 過濾（`curl_cmd.rs`）

**路由**：`Commands::Curl { args }` 接受任意 cURL 引數。

#### BR-05.1：靜默模式注入

應自動注入 `-s`（靜默模式）以移除進度列。

#### BR-05.2：JSON 自動偵測

- 當回應以 `{`/`[` 開頭且以 `}`/`]` 結尾時，嘗試透過 `json_cmd::filter_json_string` 壓縮為 JSON 結構描述（深度 5）
- 僅當壓縮後長度小於等於原始長度時才使用壓縮結果（防止小型 JSON 膨脹，issue #297）
- 非 JSON 回應直接輸出

#### BR-05.3：長輸出截斷

- 超過 30 行的非 JSON 輸出，僅顯示前 30 行，附加 `... (N more lines, M bytes total)`
- 30 行以內的輸出，每行截斷至 200 字元

#### BR-05.4：失敗處理

指令失敗時不過濾回應本體（避免 HTML 錯誤頁面被 JSON 過濾器破壞），直接印出 `FAILED: curl <message>`。

---

### BR-06：wget 過濾（`wget_cmd.rs`）

**路由**：`Commands::Wget { url, output, args }`。

#### BR-06.1：檔案下載模式

- 成功時輸出 `<compact_url> ok | <filename> | <size>`
- 失敗時輸出 `<compact_url> FAILED: <error>`

#### BR-06.2：stdout 輸出模式

當指定 `-O -` 時啟用 stdout 模式（`run_stdout`）：
- 自動注入 `-q -O -`（安靜模式）
- 超過 20 行時顯示摘要 + 前 10 行，附加 `... +N more lines`
- 20 行以內全部輸出

#### BR-06.3：檔名提取

依優先順序提取檔名：
1. `-O` / `--output-document` 引數
2. wget stderr 中的 `Sauvegarde en` 或 `Saving to` 訊息
3. URL 路徑末段（移除查詢參數）
4. 預設 `index.html`

#### BR-06.4：URL 壓縮

- 移除 `https://` 或 `http://` 協定前綴
- 超過 50 字元時截斷為前 25 字元 + `...` + 後 20 字元

#### BR-06.5：錯誤訊息解析

辨識常見 HTTP 錯誤碼（404、403、401、500）及連線錯誤（DNS 失敗、逾時、SSL 錯誤、連線拒絕），回傳人類可讀的簡短訊息。

---

### BR-07：PostgreSQL（psql）過濾（`psql_cmd.rs`）

**路由**：`Commands::Psql { args }` 接受任意 psql 引數。

#### BR-07.1：輸出格式偵測

根據輸出內容自動選擇過濾策略：
- 包含 `-[ RECORD N ]-` 模式 → 展開格式過濾
- 包含 `-+-` 或 `---+---` 分隔線 → 表格格式過濾
- 其他（如 `COPY 5`、`SET`、`NOTICE`）→ 直接輸出不過濾

#### BR-07.2：表格格式過濾

- 移除分隔線（`----+----`）
- 移除行數統計（`(N rows)`）
- 移除欄位填充空白
- 以 tab 字元分隔各欄位
- 資料列上限 `MAX_TABLE_ROWS = 30`，超過則附加 `... +N more rows`

#### BR-07.3：展開格式過濾

- 將 `-[ RECORD N ]-` 區塊轉換為單行 `[N] <key>=<value> <key>=<value> ...`
- 移除 `(N rows)` 統計
- 記錄上限 `MAX_EXPANDED_RECORDS = 20`，超過則附加 `... +N more records`

#### BR-07.4：Tee 恢復機制

psql 過濾器啟用 `.tee("psql")` 選項，當輸出被截斷或過濾失敗時，完整原始輸出可透過 tee 機制恢復。

---

## 跨域依賴

### 核心基礎設施依賴

| 依賴模組 | 用途 | 引用來源 |
|----------|------|----------|
| `core::tracking::TimedExecution` | 計時與 token 節省追蹤（SQLite） | 所有過濾器 |
| `core::runner::run_filtered` | 統一指令執行 + 過濾 + 追蹤流水線 | docker logs, kubectl, psql, compose |
| `core::runner::run_passthrough` | 無過濾直通執行 | Docker/kubectl/compose 未匹配子指令 |
| `core::utils::resolved_command` | 解析指令路徑 | 所有過濾器 |
| `core::utils::exit_code_from_output` | 提取結束碼並傳播 | 所有過濾器 |
| `core::utils::shorten_arn` | AWS ARN 縮短 | ECS, IAM |
| `core::utils::truncate_iso_date` | ISO 日期截斷 | CloudFormation, RDS, IAM, S3 |
| `core::utils::human_bytes` | 位元組人類可讀格式 | S3 objects |
| `core::utils::join_with_overflow` | 列表截斷與溢出提示 | 多數 AWS 過濾器 |
| `core::utils::truncate` | 字串截斷 | cURL, SQS |
| `core::tee::tee_and_hint` / `force_tee_hint` | 失敗/截斷時寫出完整原始輸出 | AWS 過濾器 |
| `json_cmd::filter_json_string` | JSON 結構描述壓縮 | cURL, AWS 泛用路徑 |
| `log_cmd::run_stdin_str` | 日誌去重引擎 | Docker logs, kubectl logs, compose logs |

### 指令列舉路由（`src/main.rs`）

- `Commands::Aws` → `aws_cmd::run()`
- `Commands::Docker` → `DockerCommands` 子指令列舉 → `container::run()` 或 passthrough
- `Commands::Kubectl` → `KubectlCommands` 子指令列舉 → `container::run()` 或 passthrough
- `Commands::Curl` → `curl_cmd::run()`
- `Commands::Wget` → `wget_cmd::run()` 或 `wget_cmd::run_stdout()`
- `Commands::Psql` → `psql_cmd::run()`

---

## 關鍵程式碼路徑

| 檔案 | 職責 |
|------|------|
| `src/cmds/cloud/mod.rs` | 模組定義（automod） |
| `src/cmds/cloud/aws_cmd.rs` | AWS CLI 全系列過濾：26 個專用過濾器 + 泛用 JSON 壓縮 |
| `src/cmds/cloud/container.rs` | Docker（ps/images/logs）、Docker Compose（ps/logs/build）、kubectl（pods/services/logs） |
| `src/cmds/cloud/curl_cmd.rs` | cURL 靜默模式 + JSON 自動偵測 + 長輸出截斷 |
| `src/cmds/cloud/wget_cmd.rs` | wget 進度列移除 + 檔名提取 + URL 壓縮 + 錯誤解析 |
| `src/cmds/cloud/psql_cmd.rs` | psql 表格/展開格式偵測與壓縮 |
| `src/main.rs` | `Commands` 列舉定義與路由分發 |
