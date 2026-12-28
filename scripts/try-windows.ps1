# Installs the app, opens the panel, and checks that a reminder arrives with the app closed.
# Leaves pictures of the screen in shots/. Made for the machines of GitHub Actions.
$ErrorActionPreference = "Stop"
New-Item -ItemType Directory -Force shots | Out-Null
$out = Join-Path (Get-Location) "shots"

function Save-Screen($name) {
    Add-Type -AssemblyName System.Windows.Forms, System.Drawing
    $area = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $image = New-Object System.Drawing.Bitmap $area.Width, $area.Height
    [System.Drawing.Graphics]::FromImage($image).CopyFromScreen($area.Location, [System.Drawing.Point]::Empty, $area.Size)
    $image.Save((Join-Path $out "$name.png"))
}

function Read-Check {
    # The app has no console of its own, so its answer goes through a file.
    $file = Join-Path $env:TEMP "daysleft-check.txt"
    Start-Process $exe -ArgumentList "--check" -Wait -NoNewWindow -RedirectStandardOutput $file
    Get-Content $file
}

$setup = Get-ChildItem target/release/bundle/nsis/*-setup.exe | Select-Object -First 1
Start-Process $setup.FullName -ArgumentList "/S" -Wait
$exe = Join-Path $env:LOCALAPPDATA "DaysLeft/days-left.exe"
if (-not (Test-Path $exe)) { throw "The installer did not put the app at $exe" }

# 1. The first start opens the panel by itself.
$env:DAYSLEFT_DIR = Join-Path $env:TEMP "daysleft-first"
Start-Process $exe
Start-Sleep 12
Save-Screen "1-first-start"
if (-not (Get-Process days-left -ErrorAction SilentlyContinue)) { throw "The app is not running" }
$check = Read-Check
$check
if (-not ($check -match "waiting reminders: [1-9]")) { throw "Windows holds no reminders" }
Stop-Process -Name days-left
Start-Sleep 2

# 2. A reminder two minutes from now, for tomorrow, with the app closed.
$env:DAYSLEFT_DIR = Join-Path $env:TEMP "daysleft-reminder"
New-Item -ItemType Directory -Force $env:DAYSLEFT_DIR | Out-Null
$day = (Get-Date).AddMinutes(2).AddDays(1)
$at = (Get-Date).AddMinutes(2).ToString("HH:mm")
@{ version = 1; events = @(@{ id = "try"; name = "Thử lời nhắc"; day = $day.Day; month = $day.Month; year = $day.Year; repeat = "once"; remind = @(1) }) } |
    ConvertTo-Json -Depth 5 | Set-Content (Join-Path $env:DAYSLEFT_DIR "events.json") -Encoding utf8NoBOM
@{ welcomed = $true; hour = $at } | ConvertTo-Json | Set-Content (Join-Path $env:DAYSLEFT_DIR "state.json") -Encoding utf8NoBOM
Start-Process $exe
Start-Sleep 8
Stop-Process -Name days-left
Read-Check
Start-Sleep 125
Save-Screen "2-reminder"
$check = Read-Check
$check
if (-not ($check -match "waiting reminders: 0")) { throw "The reminder is still waiting" }
if (-not ($check -match "shown reminders: [1-9]")) { throw "The reminder was not shown" }
"Reminder shown with the app closed."
