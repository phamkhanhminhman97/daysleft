# Installs the app and tries it on a real Windows desktop: the panel, its glass, typing Vietnamese,
# and a reminder that arrives with the app closed and is then clicked. Goes through all of it before
# it fails, so that one run shows everything. Leaves pictures and the app's logs in shots/.
# Made for the machines of GitHub Actions.
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force shots | Out-Null
$out = Join-Path (Get-Location) "shots"
$problems = [System.Collections.Generic.List[string]]::new()
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type -Namespace Try -Name Mouse -MemberDefinition @"
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint x, uint y, uint data, UIntPtr extra);
"@
$desktop = [System.Windows.Automation.AutomationElement]::RootElement
$scope = [System.Windows.Automation.TreeScope]

function Save-Screen($name) {
    $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $image = New-Object System.Drawing.Bitmap $area.Width, $area.Height
    [System.Drawing.Graphics]::FromImage($image).CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
    $image.Save((Join-Path $out "$name.png"))
    $image
}

function Find-Element($under, $where, $property, $value) {
    $under.FindFirst($where, (New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::$property), $value))
}

# Asks again and again until there is an answer or the time is up.
function Wait-For($seconds, $question) {
    $end = (Get-Date).AddSeconds($seconds)
    do { $answer = & $question; if ($answer) { return $answer }; Start-Sleep -Milliseconds 400 } while ((Get-Date) -lt $end)
}

# Where the panel is on screen, or nothing.
function Get-Panel {
    $window = Find-Element $desktop $scope::Children NameProperty "DaysLeft"
    if ($window -and -not $window.Current.IsOffscreen) { $window.Current.BoundingRectangle }
}

# The machines of GitHub Actions come with Do not disturb on, which keeps every banner away.
function Stop-Quiet {
    Start-Process "ms-settings:notifications"
    $id = "SystemSettings_Notifications_QuietHours_MuteNotification_Enabled_ToggleSwitch"
    $switch = Wait-For 30 { Find-Element $desktop $scope::Descendants AutomationIdProperty $id }
    if (-not $switch) { return "Do not disturb: no switch found" }
    $toggle = $switch.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
    if ("$($toggle.Current.ToggleState)" -eq "On") { $toggle.Toggle(); Start-Sleep 1 }
    "Do not disturb: $($toggle.Current.ToggleState)"
    Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force
}

function Test-That($what, $true_or_false) {
    if ($true_or_false) { "ok      $what" } else { "PROBLEM $what"; $problems.Add($what) }
}

# Without a graphics card Windows paints glass as one flat grey. This makes it draw the real thing.
function Start-Glass {
    New-ItemProperty -Force "HKLM:\SOFTWARE\Microsoft\Windows\Dwm" -Name ForceEffectMode -PropertyType DWord -Value 2 | Out-Null
    Stop-Process -Name dwm -Force
    Start-Sleep 6
}

# A banner takes up the corner by the tray. Windows hides it from programs that look for windows, so
# this compares pictures of that corner.
function Test-Changed($before, $now) {
    $area = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
    $changed = 0
    foreach ($i in 0..99) {
        $x, $y = ($area.Right - 340 + 32 * ($i % 10)), ($area.Bottom - 100 + 8 * [math]::Floor($i / 10))
        if ($before.GetPixel($x, $y) -ne $now.GetPixel($x, $y)) { $changed++ }
    }
    $changed -gt 80
}

# The app has no console of its own, so its answer goes through files.
function Read-Check {
    $file = Join-Path $env:TEMP "daysleft-check.txt"
    Start-Process $exe -ArgumentList "--check" -Wait -NoNewWindow -RedirectStandardOutput $file -RedirectStandardError "$file.err"
    Get-Content $file, "$file.err"
}

function Read-Log($name) {
    $log = Join-Path $env:DAYSLEFT_DIR "log.txt"
    if (Test-Path $log) { Copy-Item $log (Join-Path $out "$name.log.txt"); Get-Content $log } else { "no log at $log" }
}

"--- this machine"
Get-Service WpnService, "WpnUserService*" -ErrorAction SilentlyContinue | Format-Table Name, Status, StartType | Out-String
$webview = "HKLM:\SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"
"WebView2: $((Get-ItemProperty $webview -ErrorAction SilentlyContinue).pv)"
$colours = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"
"see-through windows: $((Get-ItemProperty $colours -ErrorAction SilentlyContinue).EnableTransparency)"
Start-Glass
Stop-Quiet

$setup = Get-ChildItem target/release/bundle/nsis/*-setup.exe | Select-Object -First 1
Start-Process $setup.FullName -ArgumentList "/S" -Wait
$exe = Join-Path $env:LOCALAPPDATA "DaysLeft/days-left.exe"
if (-not (Test-Path $exe)) { throw "The installer did not put the app at $exe" }
(New-Object -ComObject Shell.Application).MinimizeAll()
Start-Sleep 2

"--- first start, which opens the panel by itself"
$env:DAYSLEFT_DIR = Join-Path $env:TEMP "daysleft-first"
Start-Process $exe
Start-Sleep 12
Save-Screen "1-first-start" | Out-Null
$panel = Get-Panel
$area = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
"panel: $panel, free part of the screen: $area"
$check = Read-Check
$check
$log = Read-Log "1-first-start"
Test-That "the app keeps running" ([bool](Get-Process days-left -ErrorAction SilentlyContinue))
Test-That "Windows holds the reminders" ([bool]($check -match "waiting reminders: [1-9]"))
Test-That "the panel came up" ([bool]$panel)
Test-That "the panel is in the corner by the tray" ($panel -and $panel.Right -le $area.Right -and $panel.Right -ge $area.Right - 40 -and $panel.Bottom -le $area.Bottom -and $panel.Bottom -ge $area.Bottom - 40)

"--- started again while running, over a red window that the glass should let through"
$red = New-Object System.Windows.Forms.Form -Property @{ FormBorderStyle = "None"; WindowState = "Maximized"; BackColor = "Red"; ShowInTaskbar = $false }
$red.Show(); $red.Activate()
[System.Windows.Forms.Application]::DoEvents()
Start-Sleep 2
Start-Process $exe
Start-Sleep 5
[System.Windows.Forms.Application]::DoEvents()
$image = Save-Screen "2-second-start"
$panel = Get-Panel
Test-That "the panel comes back when the app is started again" ([bool]$panel)
if ($panel) {
    $sum = @(0, 0, 0); $count = 0
    for ($x = $panel.Left + 10; $x -lt $panel.Right - 10; $x += 9) {
        for ($y = $panel.Top + 10; $y -lt $panel.Bottom - 10; $y += 9) {
            $c = $image.GetPixel([int]$x, [int]$y); $sum[0] += $c.R; $sum[1] += $c.G; $sum[2] += $c.B; $count++
        }
    }
    $mean = $sum | ForEach-Object { [math]::Round($_ / $count) }
    "mean colour of the panel over red: $mean"
    Test-That "the glass lets the colour behind it through" ($mean[0] - $mean[1] -gt 10)
}

"--- a line typed into the form"
[System.Windows.Forms.SendKeys]::SendWait("^n")
Start-Sleep 2
[System.Windows.Forms.SendKeys]::SendWait("Giỗ bà nội 12/3 âm")
Start-Sleep 2
Save-Screen "3-typing" | Out-Null
[System.Windows.Forms.SendKeys]::SendWait("{ESC}{ESC}")
Start-Sleep 2
$red.Close()
Read-Log "3-typing"
Stop-Process -Name days-left -ErrorAction SilentlyContinue
Start-Sleep 2

"--- dark, opened by the address a notification has"
$env:DAYSLEFT_THEME = "dark"
Start-Process $exe -ArgumentList "daysleft://event/quoc-khanh"
Start-Sleep 7
Save-Screen "4-dark" | Out-Null
Test-That "the address opens the panel with the app closed before" ([bool](Get-Panel))
Read-Log "4-dark"
Stop-Process -Name days-left -ErrorAction SilentlyContinue
Remove-Item Env:DAYSLEFT_THEME
Start-Sleep 2

"--- a reminder within two minutes, with the app closed"
# In the app's own folder, because Windows will start it without the variable that names another.
Remove-Item Env:DAYSLEFT_DIR
$data = Join-Path $env:APPDATA "io.github.phamkhanhminhman97.daysleft"
New-Item -ItemType Directory -Force $data | Out-Null
$due = (Get-Date).AddSeconds(100)
$due = $due.Date.AddHours($due.Hour).AddMinutes($due.Minute)
$day = $due.AddDays(1)
@{ version = 1; events = @(@{ id = "try"; name = "Thử lời nhắc"; day = $day.Day; month = $day.Month; year = $day.Year; repeat = "once"; remind = @(1) }) } |
    ConvertTo-Json -Depth 5 | Set-Content (Join-Path $data "events.json") -Encoding utf8NoBOM
@{ welcomed = $true; hour = $due.ToString("HH:mm") } | ConvertTo-Json | Set-Content (Join-Path $data "state.json") -Encoding utf8NoBOM
Start-Process $exe
Start-Sleep 8
Stop-Process -Name days-left -ErrorAction SilentlyContinue
$check = Read-Check
$check
Test-That "the reminder is waiting" ([bool]($check -match "waiting reminders: 1"))
"due at $due, now $(Get-Date)"
Start-Sleep ([math]::Max(0, ($due - (Get-Date)).TotalSeconds - 3))
$before = Save-Screen "5-reminder"
$banner = Wait-For 30 { Test-Changed $before (Save-Screen "5-reminder") }
"banner: $banner, now $(Get-Date)"
# A pointer resting on the banner keeps it on screen.
[Try.Mouse]::SetCursorPos($area.Right - 200, $area.Bottom - 60) | Out-Null
Start-Sleep 1
Save-Screen "5-reminder" | Out-Null
Test-That "the reminder came up as a banner" ([bool]$banner)
$check = Read-Check
$check
Test-That "the reminder is no longer waiting" ([bool]($check -match "waiting reminders: 0"))
Test-That "Windows keeps the reminder in its list" ([bool]($check -match "shown reminders: 1"))
if ($banner) {
    [Try.Mouse]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
    [Try.Mouse]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep 8
    Save-Screen "6-clicked" | Out-Null
    Test-That "a click on the banner opens the panel" ([bool](Get-Panel))
}
$env:DAYSLEFT_DIR = $data
Read-Log "6-clicked"

if ($problems.Count) { throw "$($problems.Count) problem(s): $($problems -join '; ')" }
"Everything passed."
