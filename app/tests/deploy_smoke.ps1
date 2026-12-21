#requires -Version 7.0
# 使用临时安装目录、模拟进程和构建产物运行完整部署脚本，不接触真实应用。
$ErrorActionPreference = 'Stop'
$deploy = Join-Path $PSScriptRoot '../../scripts/rebuild-and-restart.ps1'
$previousLocal = $env:LOCALAPPDATA
$root = [IO.Directory]::CreateTempSubdirectory('sticky-deploy-test-').FullName
$release = Join-Path $root 'release'
$program = Join-Path $root '桌面小贴士'
$exe = Join-Path $program 'desktop-sticky-tips.exe'
$mcp = Join-Path $program 'sticky-tips-mcp.exe'

function Assert-Deployment($Condition, $Message) {
    if (!$Condition) { throw "$scenario - $Message" }
}

function npm.cmd { $global:LASTEXITCODE = 0 }
function cargo {
    $global:LASTEXITCODE = 0
    if ($args[0] -eq 'metadata') { @{target_directory=$root} | ConvertTo-Json }
}
function Stop-Process { throw '不允许强制停止进程' }
function Get-Process {
    if ($scenario -eq 'offline' -or $state.exited) { return }
    $path = if ($scenario -eq 'foreign') { Join-Path $root 'foreign.exe' } else { $exe }
    $running = [pscustomobject]@{Path=$path; Id=1234; HasExited=$false; ExitCode=0}
    $running | Add-Member ScriptProperty Handle { $state.handleOpened = $true; return 1 }
    if ($scenario -eq 'crashed') { $running.ExitCode = 1 }
    $running | Add-Member ScriptMethod WaitForExit {
        param($milliseconds)
        Assert-Deployment ($milliseconds -gt 0 -and $milliseconds -le 30000) '必须限时等待'
        Assert-Deployment ($state.requested) '尚未请求退出'
        Assert-Deployment ([IO.File]::ReadAllText($exe) -eq 'old') '退出前替换了主程序'
        Assert-Deployment ([IO.File]::ReadAllText($mcp) -eq 'old-mcp') '退出前替换了桥接程序'
        $state.exited = $scenario -ne 'timeout'
        return $state.exited
    }
    return $running
}
function Start-Process {
    param($FilePath, $ArgumentList, $WindowStyle, $WorkingDirectory, [switch]$PassThru)
    Assert-Deployment ($FilePath -eq $exe) '启动路径错误'
    $process = [pscustomobject]@{Id=2345; ExitCode=0}
    if ($ArgumentList) {
        Assert-Deployment (($ArgumentList -join ' ') -eq '--quit-for-update 1234') '请求未指定原实例'
        Assert-Deployment $state.handleOpened '未在发送退出请求前打开进程句柄'
        $state.requested = $true
        $process | Add-Member ScriptMethod WaitForExit { return $scenario -ne 'request-failed' }
    } else {
        $state.starts++
        $process | Add-Member ScriptMethod WaitForExit { return ($scenario -eq 'rollback' -and $state.starts -eq 1) }
    }
    return $process
}

try {
    $env:LOCALAPPDATA = $root
    [void][IO.Directory]::CreateDirectory($release)
    [void][IO.Directory]::CreateDirectory($program)
    [IO.File]::WriteAllText((Join-Path $release 'desktop-sticky-tips.exe'), 'new')
    [IO.File]::WriteAllText((Join-Path $release 'sticky-tips-mcp.exe'), 'new-mcp')
    foreach ($scenario in 'foreign','request-failed','timeout','crashed','rollback','offline','success') {
        [IO.File]::WriteAllText($exe, 'old')
        [IO.File]::WriteAllText($mcp, 'old-mcp')
        $state = @{requested=$false; exited=$false; starts=0}
        $failure = ''
        try { & $deploy 6>$null } catch { $failure = $_.Exception.Message }
        $expected = switch ($scenario) {
            'foreign' { '其他路径' }
            'request-failed' { '未能发送' }
            'timeout' { '未正常退出' }
            'crashed' { '未正常退出' }
            'rollback' { '已恢复并启动原版本' }
            default { '^$' }
        }
        Assert-Deployment ($failure -match $expected) "意外结果 $failure"
        $version = if ($failure) { 'old' } else { 'new' }
        Assert-Deployment ([IO.File]::ReadAllText($exe) -eq $version) '主程序不匹配'
        Assert-Deployment ([IO.File]::ReadAllText($mcp) -eq "$version-mcp") '桥接程序不匹配'
        $starts = if ($scenario -eq 'rollback') { 2 } elseif ($failure) { 0 } else { 1 }
        Assert-Deployment ($state.starts -eq $starts) '启动次数错误'
        Assert-Deployment ($state.requested -eq ($scenario -notin 'offline','foreign')) '错误的退出请求'
        Write-Host "PASS $scenario"
    }
} finally {
    $env:LOCALAPPDATA = $previousLocal
    if ((Split-Path $root) -eq [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath()) -and
        (Split-Path $root -Leaf) -like 'sticky-deploy-test-*') {
        Remove-Item -LiteralPath $root -Recurse
    }
}
