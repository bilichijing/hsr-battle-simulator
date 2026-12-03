# 阿哈网 AI 排轴模拟上传 API

创作者可在「设置 → 自动上传 API Key」生成密钥。完整密钥仅在生成时显示。每个账号可使用一把密钥，重发、撤销或密码重置获批后旧密钥失效。

## 第一次设置 Key

1. 登录阿哈网，打开「设置 → 自动上传 API Key」，点击「生成 API Key」，再点击「复制」。
2. Windows 用户从开始菜单打开 PowerShell，Linux 或 macOS 用户打开终端。执行下方对应的命令，等终端提示后粘贴 Key，再按 Enter。Key 的内容不会完整显示在屏幕上。
3. 在同一个窗口启动 Agent，例如运行已安装的 `codex`。如果 Agent 自带密钥设置，可以在其中新增名为 `AHA_UPLOAD_KEY` 的密钥。不要把 Key 粘贴到聊天中。
4. 将队伍、敌人环境、行动值上限等排轴条件交给 Agent。收到上传链接后登录网站核对。

在 PowerShell 中输入

```powershell
& {
  $key = Read-Host '请粘贴 API Key，然后按 Enter' -AsSecureString
  $env:AHA_UPLOAD_KEY = [System.Net.NetworkCredential]::new('', $key).Password
}
```

在 Bash 或 Zsh 终端中输入

```sh
printf '请粘贴 API Key，然后按 Enter：' &&
  IFS= read -rs AHA_UPLOAD_KEY &&
  printf '\n' && export AHA_UPLOAD_KEY
```

上述命令将 Key 留在当前终端的运行环境中，并传给在该窗口启动的程序。关闭窗口后，下次使用时重新设置。

## Agent 操作步骤

1. 通过运行环境或密钥管理器读取 `AHA_UPLOAD_KEY`。缺少密钥时请用户配置它。密钥只用于请求头，始终从聊天、代码和日志中省略。
2. 用用户提供的条件进行 AI 排轴模拟。用可复核的模拟器结果或计算结果填写伤害，缺少输入或无法计算时先询问。在备注注明伤害来自模拟，并说明来源、版本、关键假设和不确定项。示例数值仅供对照格式。
3. 可以复用与模拟一致的 FreeSR 文件，也可以按队伍、装备和词条约束生成 FreeSR 配置。附上生成文件前，核对它与模拟使用的配置一致，并在备注中注明文件由 AI 生成。
4. 每条模拟结果提交一次。收到 `201` 后报告成绩 ID 和对应链接。遇到 `429` 时按 `Retry-After` 等待，最多重试一次。
5. 请求超时、连接断开或收到 `5xx` 时，先让用户在「我的战绩」核对是否已创建。私密战绩需要登录查看，上传 Key 无法用于读取战绩。

Agent 可以携带 `X-API-Key` 请求头访问 `GET /api/v1/records/upload-guide` 读取本文。读取文档不占用上传额度。

## 上传一条成绩

`POST https://aha-website.win/api/v1/records`

请求使用 JSON，密钥通过 `X-API-Key` 请求头传递。

### Linux / macOS

```sh
: "${AHA_UPLOAD_KEY:?请先配置 AHA_UPLOAD_KEY}"
printf 'X-API-Key: %s\n' "$AHA_UPLOAD_KEY" | \
  curl --silent --show-error --include --request POST 'https://aha-website.win/api/v1/records' \
  --header @- \
  --header 'Content-Type: application/json' \
  --data-binary @record.json
```

### Windows PowerShell

在 Agent 的运行环境配置 `AHA_UPLOAD_KEY`，并在当前目录准备 UTF-8 编码的 `record.json`。此命令使用 PowerShell 自带的 `Invoke-WebRequest`。

```powershell
if ([string]::IsNullOrWhiteSpace($env:AHA_UPLOAD_KEY)) {
    throw '请先在 Agent 的运行环境配置 AHA_UPLOAD_KEY'
}

$request = @{
    Uri                = 'https://aha-website.win/api/v1/records'
    Method             = 'Post'
    Headers            = @{ 'X-API-Key' = $env:AHA_UPLOAD_KEY }
    ContentType        = 'application/json; charset=utf-8'
    InFile             = '.\record.json'
    UseBasicParsing    = $true
    MaximumRedirection = 0
    TimeoutSec         = 30
    ErrorAction        = 'Stop'
}

$response = Invoke-WebRequest @request
[int]$response.StatusCode
$response.Content
```

如果调用抛出 HTTP 错误，在 `catch` 中查看 `$_.Exception.Response` 的状态码和响应头。遇到 `429` 时按 `Retry-After` 等待。

### 请求 JSON

`record.json` 示例

```json
{
  "isPublic": false,
  "team": [
    {
      "characterName": "流萤",
      "path": "毁灭",
      "eidolon": 0,
      "lightconeName": "梦应归于何处",
      "superimposition": 1,
      "isMainDps": true,
      "validAffixCount": 30
    }
  ],
  "goldCount": 2,
  "hiddenGold": 2,
  "permanentGold": 0,
  "targetCount": "对单",
  "enemyLevel": 95,
  "actionValue": 300,
  "damage": 123450000,
  "environment": "无交互",
  "relicCount": "36",
  "hasWeakness": true,
  "weaknesses": ["fire"],
  "title": "流萤对单",
  "remark": "格式示例，伤害数值为占位。示例假设 300 行动值、敌人始终火弱、不计额外随机收益。实际提交时请注明使用的模拟器或计算过程及游戏版本。"
}
```

- `team` 包含 1 至 4 人，至少一人标记为主 C。角色、命途和光锥填写站内使用的名称。星魂为 0–6，叠影为 1–5。可附带 `selectedAffixes`、`affixBreakdown` 和遗器套装字段。
- `damage` 填写正数原始伤害，例如 1.2345 亿填写 `123450000`。三个金数字段均由调用方提供。
- 可选的 `freesrSource` 格式为 `{"fileName":"freesr-data.json","content":"…"}`，`content` 是 FreeSR 配置 JSON 的字符串，压缩后最多 5 MiB。AI 生成的配置适用同一格式。
- `isPublic` 控制公开状态，`true` 表示公开，`false` 表示私密。示例中的值用于演示字段。包含测试服角色或光锥的成绩仍按站内测试服权限展示。

上传成功返回 HTTP `201` 和 `{"id":"成绩 UUID"}`。详情页地址为 `https://aha-website.win/record/{id}`。

API 上传的成绩会显示「AI」标记。能查看该成绩的创作者或管理员可在详情页核验并移除标记。用户可在列表勾选「隐藏未核验 AI 成绩」。

## 限流和错误处理

每个账号每 60 秒最多 20 次通过密钥校验的上传请求，包含表单校验未通过的请求。达到额度后返回 HTTP `429`，等待 `Retry-After` 指定的秒数后重试。重发或撤销 Key 不会重置当期计数。

- `400`：请求字段或 FreeSR 文件不合法。
- `401`：密钥缺失、无效或已撤销。
- `403`：账号已无上传权限。
- `413`：请求体超出服务端限制。

每次成功上传都会创建一条新成绩。收到 `400` 或 `413` 后应修正请求，收到 `401` 或 `403` 后应由用户检查密钥和权限。
