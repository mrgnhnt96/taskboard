# Check a published Taskboard for Windows on a clean machine, beside the released Midna, one step at
# a time and in this order:
#   pwsh packaging/windows/release-check.ps1 midna -Zip Midna-0.2.0-windows-x86_64.zip
#   pwsh packaging/windows/release-check.ps1 install -Zip Taskboard-0.2.0-windows-x64.zip -Version 0.2.0
#
#   midna      install Midna and open it
#   claude     install the real Claude Code and point it at stub-claude-api.ps1
#   install    unzip Taskboard and open it, as a person would
#   hooks      press Install hooks in the app
#   work       start a task from the app: Midna opens a terminal running Claude Code, whose own hooks
#              tell the board about the session, the prompt, a commit and the reply
#   owner      a copy of a program under the app's name, started in a Midna terminal, can't start a task
#   sign-in    run the startup entry's own command, as signing in does
#   update     press Restart to update once the app has found -Version by itself; the board keeps its
#              data. Install an older build first (check-release-windows.yml makes one).
#   uninstall  run the Settings > Apps uninstall command
#
# install-check.ps1 checks every entry the install makes and the uninstall removes, on every build
# before it's published. This checks what needs the published release, Midna or a real agent.
#
# The board takes a start only from an app that was opened from the desktop, so everything a person
# would double-click is opened through Windows Explorer here.
#
# It installs the real Midna and Taskboard and writes this user's Claude Code settings, so it only
# runs on a throwaway machine: CI must be set.
param(
    [Parameter(Mandatory, Position = 0)][ValidateSet('midna', 'claude', 'install', 'hooks', 'work', 'owner', 'sign-in', 'update', 'uninstall')][string]$Step,
    [string]$Version,
    [string]$Zip,
    # Where the screenshots go.
    [string]$Shots = 'shots'
)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$install = "$env:LOCALAPPDATA\Programs\Taskboard"
$app = "$install\taskboard-app.exe"
$data = "$env:USERPROFILE\.config\taskboard"
$bin = "$env:USERPROFILE\.local\bin"
$tb = "$bin\tb.exe"
$claude = "$bin\claude.exe"
$claudeHome = "$env:USERPROFILE\.claude"
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$appsKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\com.mrgnhnt.taskboard'
$midnaApp = "$env:LOCALAPPDATA\Programs\Midna\midna-app.exe"
$midnaHome = "$env:LOCALAPPDATA\com.mrgnhnt.midna"
$midna = "$bin\midna.exe"
$board = 'http://127.0.0.1:8792/tasks/api'
$stubPort = 8765
# Not the temp folder: its path can be a short name (RUNNER~1), and Claude trusts a folder by name.
$work = "$env:USERPROFILE\taskboard-release-check"
$project = "$work\stub-project"

if (-not $env:CI) { throw 'This installs and removes the real Taskboard and Midna. It only runs on CI.' }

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
# program started, and the board keeps running.
function Run([string]$exe, [string]$arguments) {
    $p = Start-Process $exe $arguments -PassThru
    $null = $p.Handle # keeps ExitCode readable after it exits
    if (-not $p.WaitForExit(120000)) { throw "FAIL $exe $arguments is still running after 2 minutes" }
    $p.ExitCode
}
# A command line as the registry holds it: "C:\...\taskboard-app.exe" --flag
function Split-Command([string]$command) {
    if ($command -notmatch '^"([^"]+)" (.+)$') { throw "FAIL not a quoted command: $command" }
    $Matches[1], $Matches[2]
}
# Double-click it: Explorer starts the program, or opens the link.
function Open-From-Desktop([string]$what) { Start-Process explorer.exe "`"$what`"" }
function Window([string]$exe) {
    Get-Process ([IO.Path]::GetFileNameWithoutExtension($exe)) -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -eq $exe -and $_.MainWindowHandle -ne 0 } | Select-Object -First 1
}
function Processes { @(Get-Process -Name taskboard-app, taskboardd, tb -ErrorAction SilentlyContinue) }
function Board([string]$path) {
    try { Invoke-RestMethod "$board/$path" -TimeoutSec 5 } catch { $null }
}
function Midna-Json {
    $out = & $midna @args --json 2>$null | Out-String
    if ($LASTEXITCODE -eq 0 -and $out) { $out | ConvertFrom-Json }
}
function New-Task([string]$title) {
    $said = & $tb task new $title --detail 'Commit what the stub says, then say it.' --project stub-project --lane shared --est 5m 2>&1 | Out-String
    if ($LASTEXITCODE -ne 0 -or $said -notmatch '\bT\d+\b') { throw "FAIL tb task new: $said" }
    $Matches[0]
}
# A button in the app's window whose name matches, by what it tells a screen reader.
function Button([string]$name) {
    Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
    $window = Window $app
    if (-not $window) { return }
    $buttons = [Windows.Automation.PropertyCondition]::new([Windows.Automation.AutomationElement]::ControlTypeProperty, [Windows.Automation.ControlType]::Button)
    $all = [Windows.Automation.AutomationElement]::FromHandle($window.MainWindowHandle).FindAll([Windows.Automation.TreeScope]::Descendants, $buttons)
    $script:names = @($all | ForEach-Object { $_.Current.Name })
    $all | Where-Object { $_.Current.Name -match $name } | Select-Object -First 1
}
# Click it with the mouse. The window fills the screen first: the runner's is small enough that the
# app's own size runs under the taskbar.
function Press([string]$name) {
    if (-not ('Mouse' -as [type])) {
        Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Mouse {
    [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] static extern void mouse_event(uint flags, uint x, uint y, uint data, UIntPtr extra);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int how);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
    public static void Click(int x, int y) {
        SetCursorPos(x, y); System.Threading.Thread.Sleep(200);
        mouse_event(2, 0, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(50); mouse_event(4, 0, 0, 0, UIntPtr.Zero);
    }
}
'@
    }
    Wait-For "the app has a button '$name'" 60 { Button $name }
    $window = (Window $app).MainWindowHandle
    $null = [Mouse]::ShowWindow($window, 3)
    $null = [Mouse]::SetForegroundWindow($window)
    Start-Sleep 1
    $at = (Button $name).Current.BoundingRectangle
    Write-Host "      clicks $((Button $name).Current.Name) at $at"
    [Mouse]::Click([int]($at.X + $at.Width / 2), [int]($at.Y + $at.Height / 2))
    Start-Sleep 1
}
function Shot([string]$name) {
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $folder = (New-Item -ItemType Directory -Force $Shots).FullName
    Start-Sleep 2 # let the window draw
    $area = [Windows.Forms.SystemInformation]::VirtualScreen
    $image = [Drawing.Bitmap]::new($area.Width, $area.Height)
    [Drawing.Graphics]::FromImage($image).CopyFromScreen($area.Location, [Drawing.Point]::Empty, $area.Size)
    $image.Save((Join-Path $folder "$name.png"), [Drawing.Imaging.ImageFormat]::Png)
    Write-Host "      screenshot: $name.png"
}

# The answer to a request to start a task that says it's the app's: on the port, or on the app's
# socket, and with a secret like the one a development build of the app sends.
function As-The-App([string]$task, [string]$socket, [string]$secret) {
    $s = if ($socket) { [Net.Sockets.Socket]::new('Unix', 'Stream', 'Unspecified') } else { [Net.Sockets.Socket]::new('InterNetwork', 'Stream', 'Tcp') }
    try {
        $s.ReceiveTimeout = 20000
        if ($socket) { $s.Connect([Net.Sockets.UnixDomainSocketEndPoint]::new($socket)) } else { $s.Connect('127.0.0.1', 8792) }
        $request = "POST /tasks/api/tasks/$task/start HTTP/1.1`r`nHost: 127.0.0.1:8792`r`nX-Task-Board: 1`r`nX-Task-Board-From: app`r`n" +
            $(if ($secret) { "X-Task-Board-Token: $secret`r`n" }) +
            "Content-Type: application/json`r`nContent-Length: 14`r`nConnection: close`r`n`r`n{`"mode`":`"new`"}"
        $null = $s.Send([Text.Encoding]::ASCII.GetBytes($request))
        $buffer = [byte[]]::new(4096)
        $n = $s.Receive($buffer)
        if ([Text.Encoding]::ASCII.GetString($buffer, 0, $n) -notmatch '^HTTP/1.1 (\d+)') { throw 'no HTTP answer' }
        [int]$Matches[1]
    } finally { $s.Dispose() }
}

function Step-Midna {
    Check 'no Midna is here yet' (-not ((Test-Path $midnaApp) -or (Test-Path $midnaHome)))
    Expand-Archive $Zip "$work\midna"
    Check 'Midna installs' ((Run "$work\midna\Midna\midna-app.exe" '--install') -eq 0)
    Wait-For 'its daemon answers' 60 { (Midna-Json info).version }
    Write-Host "      Midna $((Midna-Json info).version)"
    # The first-run setup covers the terminals, so count it as done.
    [IO.File]::WriteAllText("$midnaHome\app-state.json", '{"onboarding":{"finished":true,"later":[],"passed":[]}}')
    Open-From-Desktop $midnaApp
    Wait-For 'its window is open' 60 { Window $midnaApp }
}

function Step-Claude {
    # The way Anthropic's docs install it, for this user.
    Invoke-RestMethod https://claude.ai/install.ps1 | Invoke-Expression
    Check "Claude Code is installed: $(& $claude --version)" (Test-Path $claude)

    New-Item -ItemType Directory -Force $project, $claudeHome | Out-Null
    Push-Location $project
    git init -q -b main
    git config user.name 'Release check'
    git config user.email 'release-check@example.invalid'
    git commit -q --allow-empty -m 'Start'
    # The board refuses an agent's commit on the default branch.
    git switch -q -c stub-check
    Pop-Location

    # What a person's first run answers: the theme, the key, this folder's trust and the command.
    # Not auto mode, Claude Code's own default: it has Anthropic's servers check each command.
    $key = 'sk-ant-stub-0000000000000000000000000000'
    ConvertTo-Json -Depth 5 @{
        env = @{ ANTHROPIC_BASE_URL = "http://localhost:$stubPort"; ANTHROPIC_API_KEY = $key; CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC = '1'; DISABLE_AUTOUPDATER = '1' }
        permissions = @{ defaultMode = 'default'; allow = @('Bash', 'PowerShell') }
    } | Set-Content "$claudeHome\settings.json"
    ConvertTo-Json -Depth 5 @{
        hasCompletedOnboarding = $true; theme = 'dark'
        customApiKeyResponses = @{ approved = @($key.Substring($key.Length - 20)); rejected = @() }
        projects = @{ ($project -replace '\\', '/') = @{ hasTrustDialogAccepted = $true } }
    } | Set-Content "$env:USERPROFILE\.claude.json"
}

function Step-Install {
    Check 'no Taskboard is here yet' (-not ((Test-Path $install) -or (Test-Path $data) -or (Test-Path $appsKey)))
    Expand-Archive $Zip "$work\taskboard"
    Open-From-Desktop "$work\taskboard\Taskboard\taskboard-app.exe"
    Wait-For 'opening it installs it and opens the installed app' 120 { Window $app }
    Wait-For 'the board answers' 60 { Board 'state' }
    Wait-For 'tb is installed' 30 { Test-Path $tb }
    Check "Settings > Apps lists $Version" ((Get-ItemProperty $appsKey).DisplayVersion -eq $Version)
    $login = (Get-ItemProperty $runKey).Taskboard
    Check "signing in runs $login" ($login -eq "`"$app`" --daemon")
    Wait-For 'the board sees Midna' 60 { (Board 'state').midna.up }
    # The rest must come from the installed copy alone.
    Wait-For 'the unzipped copy can go' 30 { Remove-Item -Recurse -Force "$work\taskboard" -ErrorAction SilentlyContinue; -not (Test-Path "$work\taskboard") }
    Shot 'installed'
}

function Step-Hooks {
    Press '^Health: '
    Press '^Install hooks$'
    Wait-For 'the hooks are in Claude Code''s settings' 120 {
        $hooks = (Get-Content -Raw "$claudeHome\settings.json" | ConvertFrom-Json).hooks
        $hooks.SessionStart -and $hooks.UserPromptSubmit -and $hooks.PostToolUse -and $hooks.Stop
    }
    $command = (Get-Content -Raw "$claudeHome\settings.json" | ConvertFrom-Json).hooks.SessionStart[0].hooks[0].command
    Check "they run the installed tb: $command" ($command -match 'Programs[/\\]Taskboard[/\\]tb\.exe')
    Shot 'hooks-installed'
}

function Step-Work {
    $null = & $midna projects add $project --name stub-project
    Wait-For 'the board lists the project from Midna' 60 { (Board 'projects').projects.name -contains 'stub-project' }
    $task = New-Task "Say what the stub says ($Version)"
    Write-Host "      $task"
    $before = git -C $project rev-list --count HEAD

    $stub = Start-Process pwsh "-NoProfile -File `"$PSScriptRoot\stub-claude-api.ps1`" -Port $stubPort" -WindowStyle Hidden -PassThru -RedirectStandardOutput "$work\stub.txt"
    try {
        Open-From-Desktop "taskboard://task/${task}?do=start"
        Wait-For "the app starts $task, and Midna opens its terminal" 90 { (Board "tasks/$task").session_id }
        $id = (Board "tasks/$task").session_id
        Check 'Midna runs Claude Code in it' ((Midna-Json get $id).agent -eq 'claude')
        $null = & $midna focus $id
        # What the board heard, which only Claude Code running the installed hooks can tell it.
        function Heard([string]$kind) { @((Board "sessions/$id").timeline | Where-Object kind -eq $kind) }
        Wait-For 'its hooks report the session' 90 { Heard 'start' }
        Wait-For 'and the prompt' 60 { Heard 'prompt' }
        Shot 'claude-working'
        Wait-For 'and the commit Claude Code made' 120 { (Heard 'commit').text -match '40217' }
        Wait-For 'and the reply' 120 { Heard 'reply' }
        Check 'the commit is there' ([int](git -C $project rev-list --count HEAD) -eq [int]$before + 1)
        Shot 'claude-done'
        Open-From-Desktop "taskboard://task/$task"
        Shot 'task-on-the-board'
        (Board "sessions/$id").timeline | ForEach-Object { Write-Host "      $($_.kind): $(("$($_.text)" -split "`n")[0])" }
    } catch {
        if ($id) { Write-Host (& $midna read $id --screen | Out-String); Board "sessions/$id" | ConvertTo-Json -Depth 6 | Write-Host }
        Board "tasks/$task" | Select-Object status, needs_reason, starting, jobs, log | ConvertTo-Json -Depth 6 | Write-Host
        throw
    } finally {
        Get-Content "$work\stub.txt" -ErrorAction SilentlyContinue | ForEach-Object { Write-Host "      stub: $_" }
        $stub | Stop-Process -Force -ErrorAction SilentlyContinue
    }
}

function Step-Owner {
    $task = New-Task 'Not for a copy to start'
    Check 'the installed app is open' ([bool](Window $app))
    # PowerShell under the app's name, in a terminal: it asks as the app would.
    $copy = "$work\copy"
    Copy-Item -Recurse $PSHOME $copy
    Rename-Item "$copy\pwsh.exe" 'taskboard-app.exe'
    $said = "$work\said.txt"
    Set-Content "$work\try.ps1" @"
function As-The-App {${function:As-The-App}}
`$secret = '0123456789abcdef' * 4
`$answers = [ordered]@{
    program = (Get-Process -Id `$PID).Path
    port = As-The-App '$task'
    socket = As-The-App '$task' '$data\app.sock'
    'port with a secret' = As-The-App '$task' '' `$secret
    'socket with a secret' = As-The-App '$task' '$data\app.sock' `$secret
}
`$answers | Format-Table -AutoSize
`$answers | ConvertTo-Json | Set-Content '$said.new'
Move-Item '$said.new' '$said'
Start-Sleep 300
"@
    $id = & $midna open --name renamed-copy '--' "$copy\taskboard-app.exe" -NoLogo -NoProfile -File "$work\try.ps1"
    Check "Midna opens a terminal ($id)" ($id -match '^\w+$')
    $null = & $midna focus $id
    try { Wait-For 'the renamed copy ran in it' 60 { Test-Path $said } } catch { & $midna read $id --screen | Write-Host; throw }
    Shot 'renamed-copy-refused'
    $answers = Get-Content -Raw $said | ConvertFrom-Json
    Check "it was $($answers.program)" ($answers.program -eq "$copy\taskboard-app.exe")
    foreach ($way in 'port', 'socket', 'port with a secret', 'socket with a secret') {
        Check "it is refused on the $way ($($answers.$way))" ($answers.$way -eq 403)
    }
    Check "$task is still queued" ((Board "tasks/$task").status -eq 'queued')
    $null = & $midna close $id
}

function Step-SignIn {
    Processes | Stop-Process -Force
    Wait-For 'the board is stopped' 15 { -not (Board 'state') }
    $exe, $arguments = Split-Command (Get-ItemProperty $runKey).Taskboard
    Start-Process $exe $arguments
    Wait-For 'the startup entry starts the board' 60 { Board 'state' }
    Check 'without opening the app''s window' (-not (Window $app))
    Open-From-Desktop $app
    Wait-For 'the app opens' 60 { Window $app }
}

function Step-Update {
    $old = (Get-ItemProperty $appsKey).DisplayVersion
    Check "an older build is installed ($old)" ($old -and $old -ne $Version)
    $before = Window $app
    $null = & $midna projects add $project --name stub-project
    Wait-For 'the board lists the project from Midna' 60 { (Board 'projects').projects.name -contains 'stub-project' }
    $task = New-Task 'Made before the update'
    # Only what the app found by itself in our real releases is offered here.
    Press '^Health: '
    Wait-For "the app found $Version by itself and has it ready" 600 { Button '^Restart to update$' }
    Shot 'update-ready'
    Press '^Restart to update$'

    Wait-For 'the old app quit' 60 { $before.HasExited }
    Wait-For 'the new one opened its window' 120 { Window $app }
    Wait-For "Settings > Apps lists $Version" 60 { (Get-ItemProperty $appsKey).DisplayVersion -eq $Version }
    Check "the install is $Version" ((Get-Content -Raw "$install\install.json" | ConvertFrom-Json).version -eq $Version)
    Wait-For "the board is $Version" 60 { (Invoke-RestMethod 'http://127.0.0.1:8792/tasks' -TimeoutSec 5 -ErrorAction SilentlyContinue).version -eq $Version }
    Wait-For 'tb is the new one' 30 { (Get-FileHash $tb).Hash -eq (Get-FileHash "$install\tb.exe").Hash }
    Check "$task is still on the board" ((Board "tasks/$task").title -eq 'Made before the update')
    Shot 'updated'
}

function Step-Uninstall {
    $exe, $arguments = Split-Command (Get-ItemProperty $appsKey).UninstallString
    Check 'the uninstall command exits 0' ((Run $exe $arguments) -eq 0)
    Wait-For 'the app folder is gone' 60 { -not (Test-Path $install) }
    Wait-For 'nothing of Taskboard is running' 30 { -not (Processes) }
    Check 'the Settings > Apps entry is gone' (-not (Test-Path $appsKey))
    Check 'nothing of it runs at sign-in' (-not (Get-ItemProperty $runKey).Taskboard)
    Check 'tb is gone' (-not (Test-Path $tb))
    # The plugin stays, as docs/INSTALL-windows.md says.
    Check 'its hooks are out of Claude Code''s settings' ((ConvertTo-Json (Get-Content -Raw "$claudeHome\settings.json" | ConvertFrom-Json).hooks -Depth 8) -notmatch 'Programs[/\\]+Taskboard')
    Check 'the board''s data stays' (@(Get-ChildItem $data -Filter '*.db').Count -gt 0)
    Check 'Midna still runs' ([bool](Midna-Json info).version)
    Shot 'uninstalled'
}

New-Item -ItemType Directory -Force $work | Out-Null
try {
    Write-Host "==> $Step $Version"
    switch ($Step) {
        'midna' { Step-Midna }
        'claude' { Step-Claude }
        'install' { Step-Install }
        'hooks' { Step-Hooks }
        'work' { Step-Work }
        'owner' { Step-Owner }
        'sign-in' { Step-SignIn }
        'update' { Step-Update }
        'uninstall' { Step-Uninstall }
    }
} catch {
    Write-Host "::error::$_"
    try { Shot "failed-$Step" } catch { Write-Host "no screenshot: $_" }
    if (Window $app) {
        try { Button '^(?!)'; Write-Host "buttons: $(($script:names | Sort-Object -Unique) -join ' | ')" } catch { Write-Host "no buttons: $_" }
    }
    foreach ($log in "$data\app.log", "$data\server.log", "$data\hook.log", "$midnaHome\midnad.log") {
        if (Test-Path $log) { Write-Host "--- $log"; Get-Content $log -Tail 60 | Write-Host }
    }
    Get-CimInstance Win32_Process | Where-Object Name -match 'taskboard|^tb|midna|claude|explorer' |
        Format-Table ProcessId, ParentProcessId, Name, CommandLine | Out-String -Width 250 | Write-Host
    exit 1
}
