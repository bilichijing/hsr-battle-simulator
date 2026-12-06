param(
    [string]$PayloadDir = ".\aha-upload",
    [string[]]$Files = @(
        'record-8-cost.json',
        'record-12-cost.json',
        'record-13-cost.json',
        'record-14-cost.json'
    ),
    [switch]$NonInteractive
)

$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$apiKey = $env:AHA_UPLOAD_KEY
if ([string]::IsNullOrWhiteSpace($apiKey)) {
    $apiKey = [Environment]::GetEnvironmentVariable('AHA_UPLOAD_KEY', 'User')
}
if ([string]::IsNullOrWhiteSpace($apiKey)) {
    $apiKey = [Environment]::GetEnvironmentVariable('AHA_UPLOAD_KEY', 'Machine')
}
if ([string]::IsNullOrWhiteSpace($apiKey)) {
    if ($NonInteractive) {
        throw 'AHA_UPLOAD_KEY 未配置（Process/User/Machine 均为空）。请先设置 AHA_UPLOAD_KEY 后再运行。'
    }
    $sec = Read-Host '请粘贴阿哈网 AHA_UPLOAD_KEY，然后按 Enter' -AsSecureString
    $apiKey = [System.Net.NetworkCredential]::new('', $sec).Password
}
if ([string]::IsNullOrWhiteSpace($apiKey)) {
    throw 'AHA_UPLOAD_KEY 不能为空。'
}

$uri = 'https://aha-website.win/api/v1/records'
$results = @()

foreach ($fname in $Files) {
    $path = Join-Path $PayloadDir $fname
    if (-not (Test-Path $path)) {
        throw "找不到待上传文件: $path"
    }

    $attempt = 0
    $done = $false
    while (-not $done) {
        $attempt++
        try {
            $request = @{
                Uri                = $uri
                Method             = 'Post'
                Headers            = @{ 'X-API-Key' = $apiKey }
                ContentType        = 'application/json; charset=utf-8'
                InFile             = $path
                UseBasicParsing    = $true
                MaximumRedirection = 0
                TimeoutSec         = 30
                ErrorAction        = 'Stop'
            }
            $resp = Invoke-WebRequest @request
            $status = [int]$resp.StatusCode
            $body = $resp.Content | ConvertFrom-Json
            $recId = $body.id
            $url = "https://aha-website.win/record/$recId"
            Write-Host "[OK $status] $fname -> $recId | $url" -ForegroundColor Green
            $results += [pscustomobject]@{
                File   = $fname
                Status = $status
                Id     = $recId
                Url    = $url
            }
            $done = $true
        } catch {
            $httpResp = $_.Exception.Response
            if ($null -ne $httpResp) {
                $statusCode = [int]$httpResp.StatusCode
                $errBody = ''
                try {
                    $stream = $httpResp.GetResponseStream()
                    if ($null -ne $stream) {
                        $reader = New-Object System.IO.StreamReader($stream, [System.Text.Encoding]::UTF8)
                        $errBody = $reader.ReadToEnd()
                    }
                } catch {}

                if ($statusCode -eq 429 -and $attempt -le 1) {
                    $retryAfter = 5
                    try {
                        $ra = $httpResp.Headers['Retry-After']
                        if ($ra -match '^\d+$') { $retryAfter = [int]$ra }
                    } catch {}
                    Write-Host "[429] $fname 触发限流，等待 $retryAfter 秒后重试一次..." -ForegroundColor Yellow
                    Start-Sleep -Seconds $retryAfter
                    continue
                }

                Write-Error "[FAIL $statusCode] $fname 上传失败: $errBody"
                throw
            } else {
                Write-Error "[NETWORK/TIMEOUT] $fname 请求异常（请先到「我的战绩」核对是否已创建）: $($_.Exception.Message)"
                throw
            }
        }
    }
}

Write-Host "`n全部上传完成汇总:" -ForegroundColor Cyan
$results | Format-Table -AutoSize
