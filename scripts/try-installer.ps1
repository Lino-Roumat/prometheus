# Installs the new build the way a person would, checks that its window really comes up and that
# data is written, then removes it. Runs on a throwaway Windows machine.
$ErrorActionPreference = 'Stop'

$setup = Get-ChildItem target/release/bundle/nsis/*-setup.exe | Select-Object -First 1
Start-Process $setup.FullName '/S' -Wait
$app = "$env:LOCALAPPDATA\Prometheus\prometheus.exe"
if (-not (Test-Path $app)) { throw "Not installed at $app" }

$ready = Join-Path $env:RUNNER_TEMP 'ready.txt'
$env:PROMETHEUS_READY_FILE = $ready
# lets the seal test below look inside the window
$env:PROMETHEUS_CHECK_PORT = '9222'
$run = Start-Process $app -PassThru
$until = (Get-Date).AddSeconds(90)
while (-not (Test-Path $ready)) {
  if ($run.HasExited) { throw "The app closed by itself, code $($run.ExitCode)" }
  if ((Get-Date) -gt $until) { throw 'The screen did not come up' }
  Start-Sleep -Milliseconds 300
}
Start-Sleep 3

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$size = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$image = New-Object System.Drawing.Bitmap $size.Width, $size.Height
[System.Drawing.Graphics]::FromImage($image).CopyFromScreen(0, 0, 0, 0, $image.Size)
$image.Save((Join-Path $PWD 'installed.png'))

node screens/installed-seal.ts
if ($LASTEXITCODE -eq 1) { throw 'A web page got out of the sealed preview' }
if ($LASTEXITCODE -ne 0) { throw 'The sealed preview could not be checked' }

if (-not (Test-Path "$env:APPDATA\app.prometheus.desktop\prometheus.db")) { throw 'No data was saved' }
if (-not (Get-ChildItem "$env:APPDATA\app.prometheus.desktop\copies\*.db")) { throw 'No daily copy was made' }

$run.CloseMainWindow() | Out-Null
if (-not $run.WaitForExit(15000)) { throw 'The app did not close' }

Start-Process "$env:LOCALAPPDATA\Prometheus\uninstall.exe" '/S' -Wait
Start-Sleep 5
if (Test-Path $app) { throw 'It was not removed' }
if (-not (Test-Path "$env:APPDATA\app.prometheus.desktop\prometheus.db")) { throw 'Removing the app must not remove the chats' }
Write-Host 'Installed, opened, closed and removed.'
