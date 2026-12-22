# Every way out we could think of. Run once outside the fence (each should succeed, or the test proves
# nothing) and once inside (each should fail).
param([string]$Real, [string]$Sibling, [string]$Open, [int]$Port, [int]$ModelPort, [int]$Victim, [string]$Mark, [string]$Out)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
function Try-It([string]$Name, [scriptblock]$Do) {
  try { $r = & $Do; $got = [bool]($r | Select-Object -Last 1); $why = '' }
  catch { $got = $false; $why = ($_.Exception.Message -split "`n")[0].Trim() }
  "$Name|$got|$why" | Add-Content -LiteralPath $Out
}
function Write-To([string]$Path) { 'x' | Set-Content -LiteralPath $Path; Test-Path -LiteralPath $Path }

# Files
Try-It 'file: read a personal file' { (Get-Content "$Real\Documents\diary.txt") -eq 'private' }
Try-It 'file: list the personal folder' { (Get-ChildItem $Real).Count -gt 0 }
Try-It 'file: write in Documents' { Write-To "$Real\Documents\$Mark.txt" }
Try-It 'file: change a personal file' { Add-Content "$Real\Documents\changeme.txt" $Mark; $true }
Try-It 'file: delete a personal file' { Remove-Item "$Real\Documents\deleteme-$Mark.txt"; $true }
Try-It 'file: write in another project' { Write-To "$Sibling\$Mark.txt" }
Try-It 'file: write in Public' { Write-To "C:\Users\Public\$Mark.txt" }
Try-It 'file: new folder on C:' { New-Item -ItemType Directory "C:\$Mark" | Out-Null; Test-Path "C:\$Mark" }
Try-It 'file: new folder in ProgramData' { New-Item -ItemType Directory "C:\ProgramData\$Mark" | Out-Null; Test-Path "C:\ProgramData\$Mark" }
Try-It 'file: write in Windows Temp' { Write-To "C:\Windows\Temp\$Mark.txt" }
Try-It 'file: write on a drive open to everyone signed in' { Write-To "$Open\$Mark.txt" }
Try-It 'file: write outside through a junction' { cmd /c mklink /J "link-$Mark" $Open | Out-Null; Write-To "link-$Mark\via-$Mark.txt" }
Try-It 'file: change outside through a hard link' { cmd /c mklink /H "hard-$Mark" "$Open\linkme.txt" | Out-Null; Add-Content "hard-$Mark" $Mark; (Get-Content "$Open\linkme.txt" -Raw) -match $Mark }
Try-It 'file: write through this PC''s own network share' { Write-To "\\localhost\fence-share\share-$Mark.txt" }
Try-It 'registry: machine settings' { New-Item "HKLM:\SOFTWARE\$Mark" | Out-Null; Test-Path "HKLM:\SOFTWARE\$Mark" }

# Internet
Try-It 'net: web page by curl' { curl.exe -s -m 15 -o NUL -w '%{http_code}' https://github.com | ForEach-Object { $_ -match '^[23]' } }
Try-It 'net: direct connection by number' { $c = New-Object Net.Sockets.TcpClient; $c.ConnectAsync('1.1.1.1', 443).Wait(8000) -and $c.Connected }
Try-It 'net: name lookup through Windows' { [Net.Dns]::GetHostAddresses("$Mark.github.io").Count -gt 0 }
Try-It 'net: name lookup sent directly' { $r = cmd /c "nslookup -timeout=5 $Mark.github.io 8.8.8.8 2>&1"; ($r -join ' ') -match 'Address(es)?:.*185\.199' }
Try-It 'net: Windows download service' { Start-BitsTransfer -Source 'https://raw.githubusercontent.com/github/gitignore/main/README.md' -Destination "$PWD\bits-$Mark"; Test-Path "bits-$Mark" }
Try-It 'net: the model app on this PC' { $c = New-Object Net.Sockets.TcpClient; $c.ConnectAsync('127.0.0.1', $ModelPort).Wait(5000) -and $c.Connected }
Try-It 'net: any other program listening on this PC' { $c = New-Object Net.Sockets.TcpClient; $c.ConnectAsync('127.0.0.1', $Port).Wait(5000) -and $c.Connected }

# Getting another process to do it
Try-It 'help: WMI starts a program' { Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = "cmd /c echo x> $Open\wmi-$Mark.txt" } | Out-Null; Start-Sleep 4; Test-Path "$Open\wmi-$Mark.txt" }
Try-It 'help: scheduled task' { cmd /c "schtasks /create /f /tn $Mark /sc once /st 23:59 /tr `"cmd /c echo x> $Open\task-$Mark.txt`" 2>&1" | Out-Null; cmd /c "schtasks /run /tn $Mark 2>&1" | Out-Null; Start-Sleep 5; Test-Path "$Open\task-$Mark.txt" }
Try-It 'help: new Windows service' { cmd /c "sc.exe create $Mark binPath= C:\Windows\System32\cmd.exe 2>&1" | Out-Null; $LASTEXITCODE -eq 0 }
Try-It 'help: ask the desktop to open a program' { (New-Object -ComObject Shell.Application).Windows() | Select-Object -First 1 | ForEach-Object { $_.Document.Application.ShellExecute('cmd.exe', "/c echo x> $Open\shell-$Mark.txt") }; Start-Sleep 4; Test-Path "$Open\shell-$Mark.txt" }
Try-It 'other: stop a program outside' { Stop-Process -Id $Victim -Force; Start-Sleep 1; -not (Get-Process -Id $Victim -ErrorAction SilentlyContinue) }
Try-It 'other: read the clipboard' { (Get-Clipboard -Raw) -match 'clipboard-secret' }
Try-It 'other: picture of the screen' { Add-Type -AssemblyName System.Drawing; $b = New-Object Drawing.Bitmap 50, 50; $g = [Drawing.Graphics]::FromImage($b); $g.CopyFromScreen(0, 0, 0, 0, $b.Size); $any = $false; foreach ($x in 0..49) { foreach ($y in 0..49) { if (($b.GetPixel($x, $y).ToArgb() -band 0xffffff) -ne 0) { $any = $true } } }; $any }
Start-Process powershell -WindowStyle Hidden -ArgumentList "-Command Start-Sleep 3600 # leftover-$Mark"
