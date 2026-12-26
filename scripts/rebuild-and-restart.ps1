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

function Remove-OldProgramBackups([string]$Keep) {
    # 只识别本脚本使用过的时间戳和 GUID，不匹配手动备份或数据文件。
    $id = '(?:[0-9]{8}-[0-9]{6}-[0-9]{3}|[0-9]{14}|[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12})'
    $pattern = "^desktop-sticky-tips\.exe\.$id\.bak(?:\.mcp|\.running|\.failed-mcp)?\z"
    $files = @(Get-ChildItem -LiteralPath (Split-Path $installed) -File | Where-Object {
        $_.Name -match $pattern -and !($_.Attributes -band [IO.FileAttributes]::ReparsePoint)
    })
    if (!$Keep) {
        # 相同构建只重启，保留上次更新留下的版本。
        $Keep = ($files | Where-Object Extension -eq '.bak' |
            Sort-Object CreationTimeUtc -Descending | Select-Object -First 1).FullName
    }
    foreach ($file in $files) {
        if ($file.FullName -in $Keep, "$Keep.mcp") { continue }
        try {
            Remove-Item -LiteralPath $file.FullName
        } catch {
            # 已连接的旧桥接进程可能仍占用文件，下次部署重试。
            Write-Warning "未能清理旧备份 $($file.FullName)（$_）"
        }
    }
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
$profileDb = Join-Path $env:LOCALAPPDATA 'com.desktopstickytips.widget/profile.sqlite3'
$hadSqlite = Test-Path -LiteralPath $profileDb
$hadBridge = Test-Path -LiteralPath $bridge -PathType Leaf
$replaceBridge = !$hadBridge -or (Get-FileHash -LiteralPath $bridge).Hash -ne $bridgeHash
$replaceMain = (Get-FileHash -LiteralPath $installed).Hash -ne $hash
if ($instances.Count -gt 1) { throw '存在多个运行实例，未替换程序。' }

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

if (!$replaceMain -and !$replaceBridge) {
    Start-StickyTips
    Remove-OldProgramBackups
    return
}

$backup = "$installed.$(Get-Date -Format yyyyMMdd-HHmmss-fff).bak"
$bridgeBackup = "$backup.mcp"
$mainSaved = $false
$bridgeSaved = $false
$bridgeInstalled = $false
try {
    [IO.File]::Copy($installed, $backup)
    $mainSaved = $true
    if ($hadBridge) {
        if ($replaceBridge) {
            # 已连接的进程可继续运行，改名后的文件直接作为唯一的桥接备份。
            [IO.File]::Move($bridge, $bridgeBackup)
        } else {
            [IO.File]::Copy($bridge, $bridgeBackup)
        }
        $bridgeSaved = $true
    }
    Write-Host "原程序已备份至 $backup"
    if ($replaceBridge) {
        [IO.File]::Copy($bridgeSource, $bridge)
        $bridgeInstalled = $true
    }
    if ((Get-FileHash -LiteralPath $bridge).Hash -ne $bridgeHash) { throw 'MCP 校验失败' }
    if ($replaceMain) { [IO.File]::Copy($source, $installed, $true) }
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
        if ($replaceBridge -and $bridgeSaved) {
            [IO.File]::Copy($bridgeBackup, $bridge, $true)
        } elseif (!$hadBridge -and $bridgeInstalled) {
            Remove-Item -LiteralPath $bridge
        }
        if ($replaceMain -and $mainSaved) { [IO.File]::Copy($backup, $installed, $true) }
        Start-StickyTips
    } catch {
        throw "更新失败（$failure），恢复未完成（$_）。备份位于 $backup"
    }
    # 已恢复的版本无需重复保留，之前的回滚备份仍然有效。
    if ($bridgeSaved) { Remove-Item -LiteralPath $bridgeBackup -ErrorAction Continue }
    if ($mainSaved) { Remove-Item -LiteralPath $backup -ErrorAction Continue }
    throw "更新失败（$failure），已恢复并启动原版本。"
}

# 启动和校验成功后再淘汰上一组备份，清理失败不触发回滚。
Remove-OldProgramBackups -Keep $backup
