# Installs the new build the way a person would, over the version that is published now. Checks that its
# window really comes up and that data is kept and written, then removes it. Runs on a throwaway Windows machine.
$ErrorActionPreference = 'Stop'

$app = "$env:LOCALAPPDATA\Prometheus\prometheus.exe"
$ready = Join-Path $env:RUNNER_TEMP 'ready.txt'
$env:PROMETHEUS_READY_FILE = $ready
# lets the tests below look inside the window
$env:PROMETHEUS_CHECK_PORT = '9222'

function Install($setup, $arguments = '/S') {
  Start-Process $setup.FullName $arguments -Wait
  if (-not (Test-Path $app)) { throw "Not installed at $app" }
}
# the window stays hidden until there is something to see, and a hidden one can't be closed
function Wait-Screen($run) {
  $until = (Get-Date).AddSeconds(90)
  while (-not (Test-Path $ready)) {
    if ($run.HasExited) { throw "The app closed by itself, code $($run.ExitCode)" }
    if ((Get-Date) -gt $until) { throw 'The screen did not come up' }
    Start-Sleep -Milliseconds 300
  }
  Start-Sleep 3
}
function Open-App {
  Remove-Item $ready -ErrorAction SilentlyContinue
  $run = Start-Process $app -PassThru
  Wait-Screen $run
  $run
}
function Close-App($run) {
  $run.Refresh()
  if (-not $run.CloseMainWindow()) { throw 'The app has no window to close' }
  if (-not $run.WaitForExit(15000)) { throw 'The app did not close' }
}

$setup = Get-ChildItem target/release/bundle/nsis/*-setup.exe | Select-Object -First 1
$version = (Get-Content package.json -Raw | ConvertFrom-Json).version

# the version people have now comes first, so that this one is tried as an update
$tags = gh api "repos/$env:GITHUB_REPOSITORY/releases?per_page=100" --jq '.[] | select(.draft or .prerelease | not) | .tag_name'
if ($LASTEXITCODE -ne 0) { throw 'The published versions could not be listed' }
$before = $tags | Where-Object { $_ -ne "v$version" } | Select-Object -First 1
if ($before) {
  $old = Join-Path $env:RUNNER_TEMP 'before'
  gh release download $before --repo $env:GITHUB_REPOSITORY --pattern '*-setup.exe' --dir $old
  if ($LASTEXITCODE -ne 0) { throw "$before could not be downloaded" }
  Install (Get-ChildItem "$old\*-setup.exe" | Select-Object -First 1)
  $run = Open-App
  node screens/installed-update.ts write
  if ($LASTEXITCODE -ne 0) { throw "Nothing could be saved in $before" }
  Close-App $run
}

if ($before) { Install $setup '/S /UPDATE' } else { Install $setup }
$installed = (Get-Item $app).VersionInfo.ProductVersion
if ($installed -notlike "$version*") { throw "$installed is installed, not $version" }
$run = Open-App
if ($before) {
  node screens/installed-update.ts read
  if ($LASTEXITCODE -ne 0) { throw "What was saved in $before is gone" }
  Write-Host "Updated from $before, and what was saved is still there."
}

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$size = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$image = New-Object System.Drawing.Bitmap $size.Width, $size.Height
[System.Drawing.Graphics]::FromImage($image).CopyFromScreen(0, 0, 0, 0, $image.Size)
$image.Save((Join-Path $PWD 'installed.png'))

node screens/installed-seal.ts
if ($LASTEXITCODE -eq 1) { throw 'A web page got out of the sealed preview' }
if ($LASTEXITCODE -ne 0) { throw 'The sealed preview could not be checked' }

node screens/installed-fence.ts
if ($LASTEXITCODE -ne 0) { throw 'Running programs could not be turned on' }
if (@(Get-LocalUser Prometheus*).Count -ne 2) { throw 'The accounts of the fence are missing' }

if (-not (Test-Path "$env:APPDATA\app.prometheus.desktop\prometheus.db")) { throw 'No data was saved' }
if (-not (Get-ChildItem "$env:APPDATA\app.prometheus.desktop\copies\*.db")) { throw 'No daily copy was made' }

Close-App $run

# damaged data that no copy can replace: the app says so, starts fresh when asked, and throws nothing away
$data = "$env:APPDATA\app.prometheus.desktop"
Remove-Item "$data\prometheus.db-*"
Get-ChildItem "$data\prometheus.db", "$data\copies\*.db" | ForEach-Object { Set-Content $_.FullName 'not a database' }
$run = Open-App
Remove-Item $ready
node screens/installed-damaged.ts
if ($LASTEXITCODE -ne 0) { throw 'Prometheus could not start fresh after its data was damaged' }
if (-not $run.WaitForExit(15000)) { throw 'The app that could not open the data is still running' }
if (-not (Select-String -Quiet 'not a database' "$data\kept-*\prometheus.db")) { throw 'The damaged data was not kept' }
$run = Get-Process prometheus | Select-Object -First 1
Wait-Screen $run
Close-App $run

Start-Process "$env:LOCALAPPDATA\Prometheus\uninstall.exe" '/S' -Wait
Start-Sleep 5
if (Test-Path $app) { throw 'It was not removed' }
if (Get-LocalUser Prometheus* -ErrorAction SilentlyContinue) { throw 'The accounts of the fence were left behind' }
if (Get-LocalGroup Prometheus* -ErrorAction SilentlyContinue) { throw 'The group of the fence was left behind' }
if (Test-Path "$env:ProgramData\Prometheus\fence") { throw 'The folder of the fence was left behind' }
if (-not (Test-Path "$env:APPDATA\app.prometheus.desktop\prometheus.db")) { throw 'Removing the app must not remove the chats' }
Write-Host 'Installed, opened, closed and removed.'
