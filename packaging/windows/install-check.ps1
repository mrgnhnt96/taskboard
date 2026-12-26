# Install a Taskboard for Windows release zip the way a person would, use it, and uninstall it.
#   pwsh packaging/windows/install-check.ps1 -Zip Taskboard-1.2.0-windows-x64.zip -Version 1.2.0
#
# 1. Unzips it and runs taskboard-app.exe from there: the app's folder, the board answering, the
#    window, the startup, Start menu and Settings > Apps entries, and tb on the user's Path. A script
#    that says it's the app is refused, on the port and on the app's own socket.
# 2. Ends the app and the board and runs the startup entry's own command, as signing in does.
# 3. Marks the install as an older version and runs the unzipped app again while it's running: the
#    files are swapped as an update swaps them, and the board comes back.
# 4. Runs the Settings > Apps uninstall command: everything step 1 added is gone, nothing of
#    Taskboard runs, and the board's data stays.
#
# It installs the real Taskboard into this user's profile and then removes it, so it only runs on a
# throwaway machine: CI must be set, and no Taskboard installed. package-windows.yml runs it on
# every build before a release can publish.
param([Parameter(Mandatory)][string]$Zip, [Parameter(Mandatory)][string]$Version)
$ErrorActionPreference = 'Stop'

$install = "$env:LOCALAPPDATA\Programs\Taskboard"
$app = "$install\taskboard-app.exe"
$data = "$env:USERPROFILE\.config\taskboard"
$tb = "$env:USERPROFILE\.local\bin\tb.exe"
$startMenu = "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Taskboard.lnk"
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$appsKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\com.mrgnhnt.taskboard'
$linkKey = 'HKCU:\Software\Classes\taskboard'
$work = Join-Path ([IO.Path]::GetTempPath()) "taskboard-install-check-$PID"

if (-not $env:CI) { throw 'This installs and removes the real Taskboard. It only runs on CI.' }
if ((Test-Path $install) -or (Test-Path $data) -or (Test-Path $appsKey)) { throw 'Taskboard is already on this machine.' }

function Check([string]$what, [bool]$ok) {
    if (-not $ok) { throw "FAIL $what" }
    Write-Host "  ok  $what"
}
function Wait-For([string]$what, [int]$seconds, [scriptblock]$test) {
    $until = (Get-Date).AddSeconds($seconds)
    while (-not (& $test)) {
        if ((Get-Date) -gt $until) { throw "FAIL $what (waited $seconds s)" }
        Start-Sleep -Milliseconds 250
    }
    Write-Host "  ok  $what"
}
# Run a program and return its exit code. Not Start-Process -Wait: that also waits for what the
# program started, and the app keeps running.
function Run([string]$exe, [string]$arguments) {
    $p = if ($arguments) { Start-Process $exe $arguments -PassThru } else { Start-Process $exe -PassThru }
    $null = $p.Handle # keeps ExitCode readable after it exits
    if (-not $p.WaitForExit(120000)) { throw "FAIL $exe $arguments is still running after 2 minutes" }
    $p.ExitCode
}
# A command line as the registry holds it: "C:\...\taskboard-app.exe" --flag
function Split-Command([string]$command) {
    if ($command -notmatch '^"([^"]+)" (.+)$') { throw "FAIL not a quoted command: $command" }
    $Matches[1], $Matches[2]
}
function Processes { @(Get-Process -Name taskboard-app, taskboardd, tb -ErrorAction SilentlyContinue) }
function Window { @(Get-Process -Name taskboard-app -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 }).Count -gt 0 }
function User-Path { (Get-Item 'HKCU:\Environment').GetValue('Path', '', 'DoNotExpandEnvironmentNames') }
function Startup-Entry { (Get-Item $runKey -ErrorAction SilentlyContinue)?.GetValue('Taskboard') }
function Board-Answers {
    try { (Invoke-WebRequest 'http://127.0.0.1:8792/tasks/api/state' -TimeoutSec 5).StatusCode -eq 200 } catch { $false }
}

# The answer to a request that says it's the app's, sent by this script: on the port, or on the socket.
function As-The-App([string]$socket) {
    $unix = [Net.Sockets.AddressFamily]::Unix
    $s = if ($socket) { [Net.Sockets.Socket]::new($unix, 'Stream', 'Unspecified') } else { [Net.Sockets.Socket]::new('InterNetwork', 'Stream', 'Tcp') }
    try {
        $s.ReceiveTimeout = 20000
        if ($socket) { $s.Connect([Net.Sockets.UnixDomainSocketEndPoint]::new($socket)) } else { $s.Connect('127.0.0.1', 8792) }
        $request = "POST /tasks/api/start-grants HTTP/1.1`r`nHost: 127.0.0.1:8792`r`nX-Task-Board: 1`r`nX-Task-Board-From: app`r`n" +
            "Content-Type: application/json`r`nContent-Length: 2`r`nConnection: close`r`n`r`n{}"
        $null = $s.Send([Text.Encoding]::ASCII.GetBytes($request))
        $buffer = [byte[]]::new(4096)
        $n = $s.Receive($buffer)
        if ([Text.Encoding]::ASCII.GetString($buffer, 0, $n) -notmatch '^HTTP/1.1 (\d+)') { throw 'FAIL no HTTP answer' }
        [int]$Matches[1]
    } finally { $s.Dispose() }
}

New-Item -ItemType Directory $work | Out-Null
$pathBefore = User-Path
try {
    Write-Host "==> Install $(Split-Path -Leaf $Zip)"
    Expand-Archive $Zip "$work\unzipped"
    $unzipped = "$work\unzipped\Taskboard"
    Check 'the zip holds one Taskboard folder' (((Get-ChildItem "$work\unzipped").Name -join ',') -eq 'Taskboard')
    Check "it says it's $Version" ((Get-Content -Raw "$unzipped\install.json" | ConvertFrom-Json).version -eq $Version)
    Check 'running it installs it' ((Run "$unzipped\taskboard-app.exe") -eq 0)
    Check "the app is in $install" (Test-Path $app)
    Wait-For 'the board answers' 60 { Board-Answers }
    Wait-For 'its window is open' 60 { Window }
    Wait-For 'tb is copied' 30 { Test-Path $tb }
    Check 'tb runs' ((& $tb --help | Out-String) -and $LASTEXITCODE -eq 0)
    Wait-For 'its folder is on the user Path' 30 { ((User-Path) -split ';') -contains (Split-Path $tb) }
    $target = (New-Object -ComObject WScript.Shell).CreateShortcut($startMenu).TargetPath
    Check 'the Start menu entry starts it' ((Test-Path $startMenu) -and $target -eq $app)
    Check "Settings > Apps lists $Version" ((Get-ItemProperty $appsKey).DisplayVersion -eq $Version)
    Check 'the startup entry starts the board' ((Startup-Entry) -eq "`"$app`" --daemon")
    Check 'it opens taskboard:// links' (Test-Path "$linkKey\shell\open\command")

    Check 'no secret is written for the app' (-not (Get-ChildItem -Recurse -Force $data -Filter 'app-token'))
    Check 'a script that says it is the app is refused' ((As-The-App) -eq 403)
    Check "and on the app's socket" ((As-The-App "$data\app.sock") -eq 403)

    Write-Host '==> Sign in'
    Processes | Stop-Process -Force
    Wait-For 'the board is stopped' 15 { -not (Board-Answers) }
    $exe, $arguments = Split-Command (Startup-Entry)
    Start-Process $exe $arguments
    Wait-For 'the startup entry starts it again' 60 { Board-Answers }

    Write-Host '==> Install over an older one that is running'
    Start-Process $app
    Wait-For 'its window is open' 60 { Window }
    $manifest = Get-Content -Raw "$install\install.json" | ConvertFrom-Json
    $manifest.version = '0.0.1'
    $manifest | ConvertTo-Json | Set-Content "$install\install.json"
    Check 'running the new one replaces it' ((Run "$unzipped\taskboard-app.exe") -eq 0)
    Check "the install is $Version again" ((Get-Content -Raw "$install\install.json" | ConvertFrom-Json).version -eq $Version)
    Wait-For 'the board answers' 60 { Board-Answers }
    Wait-For 'its window is open' 60 { Window }
    Wait-For 'the replaced files are gone' 30 { -not (Get-ChildItem -Force $install -Filter '.*') }
    # The rest must come from the installed copy alone.
    Remove-Item -Recurse -Force "$work\unzipped"

    Write-Host '==> Uninstall'
    $exe, $arguments = Split-Command (Get-ItemProperty $appsKey).UninstallString
    Check 'the uninstall command exits 0' ((Run $exe $arguments) -eq 0)
    Wait-For 'the app folder is gone' 60 { -not (Test-Path $install) }
    Wait-For 'nothing of Taskboard is running' 30 { -not (Processes) }
    Check 'the board is off' (-not (Board-Answers))
    Check 'the Start menu entry is gone' (-not (Test-Path $startMenu))
    Check 'the Settings > Apps entry is gone' (-not (Test-Path $appsKey))
    Check 'the startup entry is gone' ($null -eq (Startup-Entry))
    Check 'taskboard:// links are gone' (-not (Test-Path $linkKey))
    Check 'tb is gone' (-not (Test-Path $tb))
    $pathAfter = User-Path
    if ($pathAfter -ne $pathBefore) { Write-Host "      before: $pathBefore`n      after:  $pathAfter" }
    Check 'the user Path is as it was' ($pathAfter -eq $pathBefore)
    Check "the board's data stays" (@(Get-ChildItem $data -Filter '*.db').Count -gt 0)
    Write-Host "Taskboard $Version installs, starts, updates and uninstalls."
} catch {
    foreach ($log in "$data\app.log", "$data\server.log") {
        if (Test-Path $log) { Write-Host "--- $log"; Get-Content $log -Tail 60 | Write-Host }
    }
    Processes | Format-Table Id, Name, Path | Out-String | Write-Host
    if (Test-Path $install) { Get-ChildItem -Force $install | Out-String | Write-Host }
    Write-Host "::error::$_"
    exit 1
}
