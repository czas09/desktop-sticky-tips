#requires -Version 7.0
$ErrorActionPreference = 'Stop'
$app = Join-Path $PSScriptRoot '../app'
$name = 'desktop-sticky-tips'
$installed = Join-Path $env:LOCALAPPDATA "桌面小贴士/$name.exe"
if (!(Test-Path -LiteralPath $installed -PathType Leaf)) {
    throw "未找到已安装的程序 $installed"
}

function Start-StickyTips {
    $process = Start-Process -FilePath $installed -WorkingDirectory (Split-Path $installed) -PassThru
    if ($process.WaitForExit(3000)) {
        throw "启动后进程提前退出，退出码 $($process.ExitCode)"
    }
    Write-Host "桌面小贴士正在运行，PID $($process.Id)"
}

Push-Location $app
try {
    npm.cmd run desktop -- build --no-bundle
    if ($LASTEXITCODE -ne 0) { throw '构建失败，未替换程序。' }

    # 由 Cargo 解析 CARGO_TARGET_DIR、配置文件和默认目录。
    Set-Location src-tauri
    cargo build --release --bin sticky-tips-mcp
    if ($LASTEXITCODE -ne 0) { throw 'MCP 构建失败，未替换程序。' }
    $metadata = cargo metadata --format-version 1 --no-deps
    if ($LASTEXITCODE -ne 0) { throw '无法读取 Cargo 输出目录。' }
    $source = Join-Path ($metadata | ConvertFrom-Json).target_directory "release/$name.exe"
    $source = (Resolve-Path -LiteralPath $source).Path
    $hash = (Get-FileHash -LiteralPath $source).Hash
    $bridgeSource = Join-Path (Split-Path $source) 'sticky-tips-mcp.exe'
    $bridge = Join-Path (Split-Path $installed) 'sticky-tips-mcp.exe'
    $bridgeHash = (Get-FileHash -LiteralPath $bridgeSource).Hash
} finally {
    Pop-Location
}

$instances = @(Get-Process -Name $name -ErrorAction SilentlyContinue)
if ($instances | Where-Object { $_.Path -ne $installed }) {
    throw '检测到其他路径的同名实例，请先退出该实例，以免触发单实例限制。'
}
$backup = "$installed.$(Get-Date -Format yyyyMMdd-HHmmss-fff).bak"
$profileDb = Join-Path $env:LOCALAPPDATA 'com.desktopstickytips.widget/profile.sqlite3'
$hadSqlite = Test-Path -LiteralPath $profileDb
$bridgeBackup = "$backup.mcp"
$replaceBridge = !(Test-Path -LiteralPath $bridge) -or (Get-FileHash -LiteralPath $bridge).Hash -ne $bridgeHash
if ($instances.Count -gt 1) { throw '存在多个运行实例，未替换程序。' }
[IO.File]::Copy($installed, $backup)
Write-Host "原程序已备份至 $backup"
if ($replaceBridge -and (Test-Path -LiteralPath $bridge)) {
    [IO.File]::Copy($bridge, $bridgeBackup)
}

# 单实例插件把参数转发给指定 PID。退出动作仍由前端完成保存后发起。
# 旧版不认识该请求时必须先从托盘退出，不能强制停止或提前更换桥接程序。
foreach ($instance in $instances) {
    if ($instance.HasExited) { continue }
    # Get-Process 返回的外部进程需提前持有句柄，退出后才能可靠读取 ExitCode。
    $null = $instance.Handle
    $request = Start-Process -FilePath $installed -ArgumentList '--quit-for-update', $instance.Id -WindowStyle Hidden -PassThru
    if (!$request.WaitForExit(10000) -or $request.ExitCode -ne 0) {
        throw '未能发送保存退出请求，未替换程序。'
    }
    if (!$instance.WaitForExit(15000) -or $instance.ExitCode -ne 0) {
        throw '原程序未正常退出，未替换程序。请检查未保存的内容，旧版本请从托盘退出后重试。'
    }
}
if (Get-Process -Name $name -ErrorAction SilentlyContinue) {
    throw '检测到新启动的实例，未替换程序。'
}

try {
    if ($replaceBridge) {
        if (Test-Path -LiteralPath $bridge) {
            # 原子换名保留已连接的进程，下次调用由客户端重启桥接。
            Move-Item -LiteralPath $bridge -Destination "$backup.running"
        }
        [IO.File]::Copy($bridgeSource, $bridge)
    }
    if ((Get-FileHash -LiteralPath $bridge).Hash -ne $bridgeHash) { throw 'MCP 校验失败' }
    [IO.File]::Copy($source, $installed, $true)
    if ((Get-FileHash -LiteralPath $installed).Hash -ne $hash) {
        throw '更新后文件校验失败。'
    }
    Start-StickyTips
    Write-Host "MCP 已安装并校验 $bridge"
} catch {
    $failure = $_.Exception.Message
    if (!$hadSqlite -and (Test-Path -LiteralPath $profileDb)) {
        throw "启动失败（$failure），SQLite 已初始化。为防止旧版读取过期数据，已停止自动降级。原程序位于 $backup"
    }
    try {
        if (Test-Path -LiteralPath "$backup.running") {
            [IO.File]::Copy($bridgeBackup, $bridge, $true)
        } elseif ($replaceBridge -and !(Test-Path -LiteralPath $bridgeBackup) -and (Test-Path -LiteralPath $bridge)) {
            Move-Item -LiteralPath $bridge -Destination "$backup.failed-mcp"
        }
        [IO.File]::Copy($backup, $installed, $true)
        Start-StickyTips
    } catch {
        throw "更新失败（$failure），恢复未完成（$_）。备份位于 $backup"
    }
    throw "更新失败（$failure），已恢复并启动原版本。"
}
