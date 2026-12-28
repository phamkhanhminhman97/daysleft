# Installs the app and tries it on a real Windows desktop: the widget and its glass, opening, typing and
# carrying it, and a reminder that arrives with the app closed and is then clicked. Goes through all of
# it before it fails, so that one run shows everything. Leaves pictures and the app's logs in shots/.
# Made for the machines of GitHub Actions.
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force shots | Out-Null
$out = Join-Path (Get-Location) "shots"
$problems = [System.Collections.Generic.List[string]]::new()
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type -Namespace Try -Name Win -MemberDefinition @"
[StructLayout(LayoutKind.Sequential)] public struct Box { public int Left, Top, Right, Bottom; }
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint x, uint y, uint data, UIntPtr extra);
[DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string kind, string title);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr window, out Box box);
[DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint action, uint number, string text, uint flags);
"@
$desktop = [System.Windows.Automation.AutomationElement]::RootElement
$scope = [System.Windows.Automation.TreeScope]
$area = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea

function Save-Screen($name, $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds) {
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

# Where the widget is, or nothing. It is about 250 high while it is small and 650 when it is open.
function Get-Widget {
    $window = [Try.Win]::FindWindowW([NullString]::Value, "DaysLeft")
    $box = New-Object Try.Win+Box
    if ($window -ne [IntPtr]::Zero -and [Try.Win]::GetWindowRect($window, [ref]$box)) {
        [pscustomobject]@{ Left = $box.Left; Top = $box.Top; Right = $box.Right; Bottom = $box.Bottom; Open = ($box.Bottom - $box.Top) -gt 400 }
    }
}

function Send-Mouse($x, $y, $flags) {
    [Try.Win]::SetCursorPos($x, $y) | Out-Null
    Start-Sleep -Milliseconds 120
    foreach ($flag in $flags) { [Try.Win]::mouse_event($flag, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 80 }
}
function Send-Click($x, $y) { Send-Mouse $x $y @(2, 4); Start-Sleep 2 }

# Windows+D, which shows the desktop and then brings the windows back.
function Switch-Desktop {
    foreach ($press in @(0x5B, 0), @(0x44, 0), @(0x44, 2), @(0x5B, 2)) { [Try.Win]::keybd_event($press[0], 0, $press[1], [UIntPtr]::Zero) }
    Start-Sleep 3
}

# An ordinary window of another program, red and as large as it gets.
function Start-Red {
    $file = Join-Path $env:TEMP "red.ps1"
    'Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.Application]::Run((New-Object System.Windows.Forms.Form -Property @{ WindowState = "Maximized"; BackColor = "Red"; Text = "red" }))' | Set-Content $file
    Start-Process pwsh -ArgumentList "-NoProfile", "-File", $file -NoNewWindow -PassThru
    Start-Sleep 5
}
function Test-Red($image) { $c = $image.GetPixel(300, 600); $c.R -gt 240 -and $c.G -lt 15 }

# The average colour of the widget as it is on screen.
function Get-Colour($image, $box) {
    $sum = @(0, 0, 0); $count = 0
    for ($x = $box.Left + 30; $x -lt $box.Right - 30; $x += 7) {
        for ($y = $box.Top + 30; $y -lt $box.Bottom - 30; $y += 7) {
            $c = $image.GetPixel($x, $y); $sum[0] += $c.R; $sum[1] += $c.G; $sum[2] += $c.B; $count++
        }
    }
    $sum | ForEach-Object { [int]($_ / $count) }
}

# A wallpaper that runs from one colour to another, with stripes for the glass to bend.
function Set-Wallpaper($name, $from, $to) {
    $all = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $image = New-Object System.Drawing.Bitmap $all.Width, $all.Height
    $draw = [System.Drawing.Graphics]::FromImage($image)
    $fill = New-Object System.Drawing.Drawing2D.LinearGradientBrush $all, $from, $to, 60
    $draw.FillRectangle($fill, $all)
    $pen = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(150, 255, 255, 255)), 5
    for ($x = -$all.Height; $x -lt $all.Width; $x += 90) { $draw.DrawLine($pen, $x, $all.Height, $x + $all.Height, 0) }
    $file = Join-Path $env:TEMP "$name.png"
    $image.Save($file)
    [Try.Win]::SystemParametersInfoW(20, 0, $file, 3) | Out-Null
}

# The machines of GitHub Actions come with Do not disturb on, which keeps every banner away.
function Stop-Quiet {
    Start-Process "ms-settings:notifications"
    $id = "SystemSettings_Notifications_QuietHours_MuteNotification_Enabled_ToggleSwitch"
    $switch = Wait-For 30 { Find-Element $desktop $scope::Descendants AutomationIdProperty $id }
    if (-not $switch) { return "Do not disturb: no switch found" }
    $toggle = $switch.GetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern)
    # The page shows the switch before it knows its state, so one look at it is not enough.
    foreach ($try in 1..5) {
        Start-Sleep 3
        if ("$($toggle.Current.ToggleState)" -eq "Off") { break }
        $toggle.Toggle()
    }
    "Do not disturb: $($toggle.Current.ToggleState)"
    Get-Process SystemSettings -ErrorAction SilentlyContinue | Stop-Process -Force
}

function Test-That($what, $true_or_false) {
    if ($true_or_false) { "ok      $what" } else { "PROBLEM $what"; $problems.Add($what) }
}

# A banner takes up the corner by the tray. Windows hides it from programs that look for windows, so
# this compares pictures of that corner.
function Test-Changed($before, $now) {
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
Stop-Quiet

$setup = Get-ChildItem target/release/bundle/nsis/*-setup.exe | Select-Object -First 1
Start-Process $setup.FullName -ArgumentList "/S" -Wait
$exe = Join-Path $env:LOCALAPPDATA "DaysLeft/days-left.exe"
if (-not (Test-Path $exe)) { throw "The installer did not put the app at $exe" }
$shell = New-Object -ComObject Shell.Application
$shell.MinimizeAll()
Start-Sleep 2

"--- first start, which puts the widget on the desktop"
# Some of these machines come without this key, others with it. The app has to manage without.
$startup = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
if ($env:GITHUB_ACTIONS) { Remove-Item $startup -Recurse -ErrorAction SilentlyContinue }
$env:DAYSLEFT_DIR = Join-Path $env:TEMP "daysleft-first"
$began = Get-Date
Start-Process $exe
$log = Join-Path $env:DAYSLEFT_DIR "log.txt"
$drawn = Wait-For 60 { (Test-Path $log) -and (Select-String "widget: small" $log -Quiet) }
"drawn: $drawn, after $([int]((Get-Date) - $began).TotalSeconds) s"
Start-Sleep 2
Save-Screen "1-first-start" | Out-Null
$widget = Get-Widget
"widget: $widget, free part of the screen: $area"
$check = Read-Check
$check
Test-That "the app keeps running" ([bool](Get-Process days-left -ErrorAction SilentlyContinue))
Test-That "Windows holds the reminders" ([bool]($check -match "waiting reminders: [1-9]"))
Test-That "the widget is there, and small" ($widget -and -not $widget.Open)
Test-That "it is in the top right corner" ($widget -and $widget.Right -le $area.Right -and $widget.Right -ge $area.Right - 20 -and $widget.Top -ge 0 -and $widget.Top -le 20)
$run = (Get-ItemProperty $startup -ErrorAction SilentlyContinue).PSObject.Properties | Where-Object { "$($_.Value)" -match "days-left" }
Test-That "it starts again with Windows" ([bool]$run)

"--- another wallpaper, which the glass should show"
Set-Wallpaper "dark" "Navy" "DarkRed"
Start-Sleep 5
$dark = Get-Colour (Save-Screen "2-dark-wallpaper") $widget
Set-Wallpaper "light" "Gold" "LightSkyBlue"
Start-Sleep 5
$light = Get-Colour (Save-Screen "3-light-wallpaper") $widget
"colour of the widget: $dark on dark, $light on light"
Test-That "the glass follows the wallpaper" (($light[1] - $dark[1]) -gt 60)

"--- another window over it, and the desktop shown again"
$red = Start-Red
$image = Save-Screen "4-covered"
$over = Get-Colour $image $widget
Test-That "the other window is there" (Test-Red $image)
Test-That "other windows cover the widget" ($over[0] -gt 235 -and $over[1] -lt 25)
Switch-Desktop
$image = Save-Screen "5-show-desktop"
$bare = Get-Colour $image $widget
"colour there: $over covered, $bare with the desktop shown"
Test-That "Windows+D clears the other window away" (-not (Test-Red $image))
Test-That "Windows+D shows the widget" ($bare[1] -gt 60)
Switch-Desktop
Test-That "Windows+D brings the other window back" (Test-Red (Save-Screen "5-back"))

"--- started again while running, which opens it above the other window"
Start-Process $exe
Start-Sleep 5
$open = Get-Widget
$seen = Get-Colour (Save-Screen "6-open") $open
"open: $open, colour $seen"
Test-That "it opens up" ($open.Open)
Test-That "it is above the other window" ($seen[1] -gt 60)
[System.Windows.Forms.SendKeys]::SendWait("^n")
Start-Sleep 2
[System.Windows.Forms.SendKeys]::SendWait("Giỗ bà nội 12/3 âm")
Start-Sleep 2
Save-Screen "7-typing" | Out-Null
$form = Get-Widget
"form: $form"
Test-That "the form stays clear of the taskbar" ($form.Open -and $form.Bottom -le $area.Bottom)
[System.Windows.Forms.SendKeys]::SendWait("{ESC}")
Start-Sleep 1
[System.Windows.Forms.SendKeys]::SendWait("{ESC}")
Start-Sleep 2
Test-That "Escape makes it small again" (-not (Get-Widget).Open)
$over = Get-Colour (Save-Screen "7-small-again") $widget
Test-That "and puts it back under the other window" ($over[0] -gt 235 -and $over[1] -lt 25)
$red | Stop-Process
Start-Sleep 1

"--- opened with the mouse, left again, and carried away"
$widget = Get-Widget
Send-Click ($widget.Left + 80) ($widget.Top + 60)
Save-Screen "8-clicked" | Out-Null
Test-That "a click opens it" ((Get-Widget).Open)
Send-Click 300 500
Test-That "a click elsewhere makes it small again" (-not (Get-Widget).Open)
Send-Mouse ($widget.Left + 80) ($widget.Top + 60) @(2)
foreach ($i in 1..20) { [Try.Win]::SetCursorPos($widget.Left + 80 - 20 * $i, $widget.Top + 60 + 12 * $i) | Out-Null; Start-Sleep -Milliseconds 30 }
[Try.Win]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
Start-Sleep 2
$moved = Get-Widget
Save-Screen "9-carried" | Out-Null
"from $widget to $moved"
Test-That "it can be carried" ([math]::Abs($widget.Left - 400 - $moved.Left) -lt 30 -and [math]::Abs($widget.Top + 240 - $moved.Top) -lt 30 -and -not $moved.Open)

"--- what it costs while it lies there"
$app = Get-Process days-left
$all = Get-CimInstance Win32_Process
$family = @($app.Id)
do { $before = $family.Count; $family = @($family + ($all | Where-Object { $_.ParentProcessId -in $family }).ProcessId | Select-Object -Unique) } while ($family.Count -gt $before)
$measure = { Get-Process -Id $family -ErrorAction SilentlyContinue }
$cpu = (& $measure | Measure-Object CPU -Sum).Sum
Start-Sleep 30
"$($family.Count) processes, $([int]((& $measure | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB)) MB of their own, $([math]::Round((& $measure | Measure-Object CPU -Sum).Sum - $cpu, 2)) s of processor time in 30 s"
Read-Log "9-carried"
Stop-Process -Name days-left
Start-Sleep 2

"--- floating above the others, where it was put before"
$state = Join-Path $env:DAYSLEFT_DIR "state.json"
$saved = Get-Content $state -Raw | ConvertFrom-Json
$saved.float = $true
$saved | ConvertTo-Json | Set-Content $state -Encoding utf8NoBOM
$red = Start-Red
Start-Process $exe
Start-Sleep 7
$again = Get-Widget
$seen = Get-Colour (Save-Screen "10-floating") $again
"at $again, colour $seen"
Test-That "it comes back where it was" ($again.Left -eq $moved.Left -and $again.Top -eq $moved.Top)
Test-That "it floats above the other window" ($seen[1] -gt 60)
$red | Stop-Process
Read-Log "10-floating"
Stop-Process -Name days-left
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
$before = Save-Screen "11-reminder"
$banner = Wait-For 30 { Test-Changed $before (Save-Screen "11-reminder") }
"banner: $banner, now $(Get-Date)"
# A pointer resting on the banner keeps it on screen.
[Try.Win]::SetCursorPos($area.Right - 200, $area.Bottom - 60) | Out-Null
Start-Sleep 1
Save-Screen "11-reminder" | Out-Null
Test-That "the reminder came up as a banner" ([bool]$banner)
$check = Read-Check
$check
Test-That "the reminder is no longer waiting" ([bool]($check -match "waiting reminders: 0"))
Test-That "Windows keeps the reminder in its list" ([bool]($check -match "shown reminders: 1"))
if ($banner) {
    Send-Click ($area.Right - 200) ($area.Bottom - 60)
    Start-Sleep 7
    Save-Screen "12-notification" | Out-Null
    Test-That "a click on the banner opens the widget" ((Get-Widget).Open)
}
$env:DAYSLEFT_DIR = $data
Read-Log "12-notification"

"--- a larger screen at 150 %, first with the widget already there, then from the start"
# From here on this script counts in real pixels too.
[Try.Win]::SetThreadDpiAwarenessContext([IntPtr]-4) | Out-Null
$full = New-Object System.Drawing.Rectangle 0, 0, 1920, 1080
if (-not (Get-Process days-left -ErrorAction SilentlyContinue)) { Start-Process $exe; Start-Sleep 8 }
Send-Click 300 500
Set-DisplayResolution -Width 1920 -Height 1080 -Force
Start-Sleep 3
# Two steps up from 100 %. The setting has no name in the documentation of Windows.
[Try.Win]::SystemParametersInfoW(0x9F, 2, $null, 1) | Out-Null
Start-Sleep 8
$widget = Get-Widget
Save-Screen "13-larger-screen" $full | Out-Null
"widget: $widget"
Test-That "the widget grows with the scale of the screen" (($widget.Right - $widget.Left) -eq 462)
Stop-Process -Name days-left
Start-Sleep 2
$env:DAYSLEFT_DIR = Join-Path $env:TEMP "daysleft-large"
Start-Process $exe
Start-Sleep 8
$widget = Get-Widget
Save-Screen "14-scaled" $full | Out-Null
"widget: $widget"
Test-That "it is in the corner of a scaled screen" (($widget.Right - $widget.Left) -eq 462 -and $widget.Right -le 1920 -and $widget.Right -ge 1900 -and $widget.Top -le 20)
Start-Process $exe
Start-Sleep 4
$open = Get-Widget
Save-Screen "15-scaled-open" $full | Out-Null
"open: $open"
Test-That "it opens up on a scaled screen" ($open.Open -and ($open.Right - $open.Left) -eq 606 -and $open.Right -eq $widget.Right)
Read-Log "15-scaled-open"

if ($problems.Count) { throw "$($problems.Count) problem(s): $($problems -join '; ')" }
"Everything passed."
