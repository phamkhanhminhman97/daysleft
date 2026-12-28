# Installs the app and tries it on a real Windows desktop: the panel, typing Vietnamese, a click on a
# notification, and a reminder that arrives with the app closed. Goes through all of it before it
# fails, so that one run shows everything. Leaves pictures and the app's logs in shots/.
# Made for the machines of GitHub Actions.
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force shots | Out-Null
$out = Join-Path (Get-Location) "shots"
$problems = [System.Collections.Generic.List[string]]::new()
Add-Type -AssemblyName System.Windows.Forms, System.Drawing

function Save-Screen($name) {
    $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $image = New-Object System.Drawing.Bitmap $area.Width, $area.Height
    [System.Drawing.Graphics]::FromImage($image).CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
    $image.Save((Join-Path $out "$name.png"))
}

function Test-That($what, $true_or_false) {
    if ($true_or_false) { "ok      $what" } else { "PROBLEM $what"; $problems.Add($what) }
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
Save-Screen "1-first-start"
$check = Read-Check
$check
$log = Read-Log "1-first-start"
Test-That "the app keeps running" ([bool](Get-Process days-left -ErrorAction SilentlyContinue))
Test-That "Windows holds the reminders" ([bool]($check -match "waiting reminders: [1-9]"))
Test-That "the panel came up" ([bool]($log -match "panel: shown"))

"--- started again while running, then a line typed into the form"
Start-Process $exe
Start-Sleep 5
Save-Screen "2-second-start"
[System.Windows.Forms.SendKeys]::SendWait("^n")
Start-Sleep 2
[System.Windows.Forms.SendKeys]::SendWait("Giỗ bà nội 12/3 âm")
Start-Sleep 2
Save-Screen "3-typing"
[System.Windows.Forms.SendKeys]::SendWait("{ESC}{ESC}")
Start-Sleep 2

"--- the address a notification opens when it is clicked"
Start-Process "daysleft://event/quoc-khanh"
Start-Sleep 5
Save-Screen "4-from-notification"
Read-Log "4-from-notification"
Stop-Process -Name days-left -ErrorAction SilentlyContinue
Start-Sleep 2

"--- a reminder two minutes from now, with the app closed"
$env:DAYSLEFT_DIR = Join-Path $env:TEMP "daysleft-reminder"
New-Item -ItemType Directory -Force $env:DAYSLEFT_DIR | Out-Null
$day = (Get-Date).AddMinutes(2).AddDays(1)
$at = (Get-Date).AddMinutes(2).ToString("HH:mm")
@{ version = 1; events = @(@{ id = "try"; name = "Thử lời nhắc"; day = $day.Day; month = $day.Month; year = $day.Year; repeat = "once"; remind = @(1) }) } |
    ConvertTo-Json -Depth 5 | Set-Content (Join-Path $env:DAYSLEFT_DIR "events.json") -Encoding utf8NoBOM
@{ welcomed = $true; hour = $at } | ConvertTo-Json | Set-Content (Join-Path $env:DAYSLEFT_DIR "state.json") -Encoding utf8NoBOM
Start-Process $exe
Start-Sleep 8
Stop-Process -Name days-left -ErrorAction SilentlyContinue
$check = Read-Check
$check
Read-Log "5-reminder"
Test-That "the reminder is waiting" ([bool]($check -match "waiting reminders: 1"))
Start-Sleep 125
Save-Screen "5-reminder"
$check = Read-Check
$check
Test-That "the reminder is no longer waiting" ([bool]($check -match "waiting reminders: 0"))
Test-That "Windows has shown the reminder" ([bool]($check -match "shown reminders: [1-9]"))

if ($problems.Count) { throw "$($problems.Count) problem(s): $($problems -join '; ')" }
"Everything passed."
