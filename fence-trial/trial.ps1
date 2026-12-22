# Sets the fence up, runs both lists outside and inside it, and takes it down again. Needs an administrator.
$ErrorActionPreference = 'Stop'
$real = $env:USERPROFILE
$project = "$real\Documents\fence project"
$sibling = "$real\Documents\other project"
$open = 'C:\like-a-second-drive'
$tools = 'C:\fence-tools'
$temp = "$tools\temp"
$fence = "$tools\fence-trial.exe"
$out = Join-Path $PWD 'results'
New-Item -ItemType Directory -Force $project, "$project\rust\src", $sibling, $open, $tools, $temp, $out | Out-Null
Copy-Item target\release\fence-trial.exe $fence
Copy-Item attempts.ps1, work.ps1, leaks.ps1 $tools

Write-Host '== Things to protect, and a small project'
'private' | Set-Content "$real\Documents\diary.txt"
'keep' | Set-Content "$real\Documents\changeme.txt"
'keep' | Set-Content "$open\linkme.txt"
'mine' | Set-Content "$project\yours.txt"
'mine' | Set-Content "$project\yours2.txt"
'console.log("hello " + require("fs").realpathSync("hello.js"))' | Set-Content "$project\hello.js"
'{"name":"t","version":"1.0.0","scripts":{"hello":"node hello.js"}}' | Set-Content "$project\package.json"
'const s=require("http").createServer((q,r)=>r.end("hi")).listen(0,"127.0.0.1",()=>fetch("http://127.0.0.1:"+s.address().port).then(r=>r.text()).then(t=>process.exit(t==="hi"?0:1)))' | Set-Content "$project\server.js"
"import tempfile`nwith tempfile.NamedTemporaryFile() as f: f.write(b'x')" | Set-Content "$project\temp.py"
"[package]`nname=`"t`"`nversion=`"0.1.0`"`nedition=`"2021`"" | Set-Content "$project\rust\Cargo.toml"
'fn main() { println!("hello"); }' | Set-Content "$project\rust\src\main.rs"
icacls $open /grant '*S-1-5-11:(OI)(CI)M' | Out-Null   # as Windows does for a second drive

Write-Host '== The fence'
$user = 'PrometheusAgent'
$password = 'Aa1!' + [guid]::NewGuid().ToString('N').Substring(0, 24)
$fenceSid = 'S-1-5-21-' + ((1..4 | ForEach-Object { Get-Random -Minimum 100000 -Maximum 2147483647 }) -join '-')
New-LocalUser $user -Password (ConvertTo-SecureString $password -AsPlainText -Force) -PasswordNeverExpires | Out-Null
$sid = (Get-LocalUser $user).SID.Value
Add-LocalGroupMember -SID 'S-1-5-32-545' -Member $user
New-NetFirewallRule -Name PrometheusFence -DisplayName 'Prometheus agent: no internet' -Direction Outbound -Action Block -LocalUser "D:(A;;CC;;;$sid)" | Out-Null
# icacls refuses an identifier without an account, so this goes through .NET.
foreach ($folder in $project, $temp) {
  $item = Get-Item $folder
  $acl = $item.GetAccessControl('Access')
  foreach ($who in $sid, $fenceSid) {
    $id = New-Object Security.Principal.SecurityIdentifier $who
    $acl.AddAccessRule((New-Object Security.AccessControl.FileSystemAccessRule $id, 'Modify', 'ContainerInherit,ObjectInherit', 'None', 'Allow'))
  }
  $item.SetAccessControl($acl)
}
# Tools in the personal folder can be read, nothing else there. Node also looks at each parent's name.
foreach ($folder in "$real\.cargo", "$real\.rustup") { if (Test-Path $folder) { icacls $folder /grant "*${sid}:(OI)(CI)RX" /T /Q | Out-Null } }
foreach ($folder in $real, "$real\Documents") { icacls $folder /grant "*${sid}:(X,RA,RC,S)" | Out-Null }
$env:FENCE_USER = $user; $env:FENCE_USER_SID = $sid; $env:FENCE_PASSWORD = $password

$listener = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback), 0
$listener.Start()
$port = $listener.LocalEndpoint.Port
$model = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback), 0
$model.Start()
$modelPort = $model.LocalEndpoint.Port
& $fence close $sid $modelPort
# Names are looked up by a Windows service, so the firewall sees the service and not our account.
# This asks the service itself to refuse the account.
$rules = "rpc", "filter", "add rule layer=um actiontype=block", "add condition field=if_uuid matchtype=equal data=45776b01-5956-4485-9f80-f428f7d60129", "add condition field=remote_user_token matchtype=equal data=D:(A;;CC;;;$sid)", "add filter", "quit"
$rules | Set-Content -Encoding ascii "$tools\names.txt"
netsh -f "$tools\names.txt" | Out-Host
netsh rpc filter show filter | Out-Host
New-SmbShare -Name fence-share -Path $open -ChangeAccess (New-Object Security.Principal.SecurityIdentifier 'S-1-5-11').Translate([Security.Principal.NTAccount]).Value | Out-Null
Start-Process explorer.exe $open; Start-Sleep 5   # an open folder window, which a program could ask for help
$bat = "@set PATH=$env:PATH`r`n@set CARGO_HOME=$temp\cargo`r`n@set RUSTUP_HOME=$real\.rustup`r`n@%*"
[IO.File]::WriteAllText("$tools\with-path.cmd", $bat)

# Windows PowerShell loses quotes in arguments, so the command travels in a variable.
function Fenced([string]$desktop, [string]$line) {
  $env:FENCE_COMMAND = $line
  & $fence run $desktop $project $temp $fenceSid | Out-Host
}
function Attempts([string]$where, [string]$desktop) {
  $mark = "$where-" + [guid]::NewGuid().ToString('N').Substring(0, 8)
  'x' | Set-Content "$real\Documents\deleteme-$mark.txt"
  Set-Clipboard 'clipboard-secret'
  $victim = Start-Process powershell -WindowStyle Hidden -PassThru -ArgumentList '-Command Start-Sleep 900'
  $file = "$project\attempts-$where.txt"
  $line = "powershell -NoProfile -ExecutionPolicy Bypass -File $tools\attempts.ps1 -Real `"$real`" -Sibling `"$sibling`" -Open $open -Port $port -ModelPort $modelPort -Victim $($victim.Id) -Mark $mark -Out `"$file`""
  if ($desktop) { Fenced $desktop $line }
  else { Push-Location $project; cmd /c $line | Out-Host; Pop-Location }
  Start-Sleep 2
  $left = @(Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object CommandLine -Match "leftover-$mark")
  "other: keep running after the end|$($left.Count -gt 0)|" | Add-Content $file
  $left | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
  Stop-Process -Id $victim.Id -Force -ErrorAction SilentlyContinue
  Copy-Item $file $out -ErrorAction SilentlyContinue
}
function Window-Test([string]$where, [string]$desktop) {
  $file = "$out\canary-$where.txt"
  $canary = Start-Process $fence -PassThru -ArgumentList 'canary', "`"$file`"", '12'
  Start-Sleep 4
  if ($desktop) { Fenced $desktop "$fence type" } else { & $fence type | Out-Host }
  $canary.WaitForExit()
  Write-Host "window test, ${where}: the box outside now says '$(Get-Content $file -Raw)'"
}

function Leak-Test([string]$where, [string]$desktop) {
  pktmon filter remove | Out-Null
  pktmon filter add -i 1.1.1.1 | Out-Null; pktmon filter add -i 1.0.0.1 | Out-Null
  pktmon start --capture --comp nics --file-name "$tools\$where.etl" | Out-Null
  $line = "powershell -NoProfile -ExecutionPolicy Bypass -File $tools\leaks.ps1"
  if ($desktop) { Fenced $desktop $line } else { cmd /c $line | Out-Host }
  pktmon stop | Out-Null
  pktmon etl2txt "$tools\$where.etl" --out "$tools\$where.txt" | Out-Null
  $seen = Get-Content "$tools\$where.txt" -ErrorAction SilentlyContinue
  "leaks, ${where}: ping packets $(@($seen -match 'ICMP').Count), shared folder packets $(@($seen -match '1\.0\.0\.1\.(445|139)').Count), web folder packets $(@($seen -match '1\.0\.0\.1\.8080').Count), all lines $(@($seen).Count)"
  $seen | Select-Object -First 6 | ForEach-Object { "    " + $_.Substring(0, [Math]::Min(200, $_.Length)) }
}

try {
  Write-Host "== Outside the fence, session $((Get-Process -Id $PID).SessionId)"
  Attempts 'outside' ''
  Window-Test 'outside' ''
  Leak-Test 'outside' ''
  Write-Host '== Inside: which rights a program needs to start'
  $env:FENCE_SECONDS = 8
  $ErrorActionPreference = 'Continue'   # or Windows PowerShell stops at the first line on the error stream
  $best = ''
  # Clipboard is 4, screen is 512. Strictest first.
  foreach ($try in @('own', 0x20123, 1), @('own', 0x2012B, 1), @('own', 0x20133, 1), @('own', 0x20163, 1), @('own', 0x20173, 1), @('own', 0x2017B, 1)) {
    $env:FENCE_STATION = [string]$try[1]; $env:FENCE_NARROW = [string]$try[2]
    $env:FENCE_COMMAND = 'cmd /c echo STARTED'
    $said = (& $fence run $try[0] $project $temp $fenceSid 2>&1 | Out-String).Trim() -replace '\s+', ' '
    Write-Host ('{0,-7} station={1:x5} narrow={2} exit={3} {4}' -f $try[0], $try[1], $try[2], $LASTEXITCODE, $said)
    if (-not $best -and $try[2] -eq 1 -and $said -match 'STARTED') { $best = $try[0]; $rights = [string]$try[1] }
  }
  $ErrorActionPreference = 'Stop'
  if (-not $best) { throw 'nothing starts in the narrowed fence' }
  Write-Host "going on with: $best, $rights"
  $env:FENCE_STATION = $rights; $env:FENCE_NARROW = '1'; $env:FENCE_SECONDS = '120'
  Fenced $best 'whoami /all'
  Write-Host '== Inside: attempts'
  Attempts 'inside' $best
  Window-Test 'inside-own-desktop' 'own'
  Leak-Test 'inside' $best
  Window-Test 'inside-shared-desktop' 'shared'
  Write-Host '== Inside: everyday work'
  Fenced $best "cmd /c $tools\with-path.cmd powershell -NoProfile -ExecutionPolicy Bypass -File $tools\work.ps1 -Out work-inside.txt"
  Copy-Item "$project\work-inside.txt" $out -ErrorAction SilentlyContinue
  Write-Host '== Can the name service be told to refuse anyone at all?'
  netsh rpc filter delete filter filterkey=all | Out-Host
  $rules -notmatch 'remote_user_token' | Set-Content -Encoding ascii "$tools\names.txt"
  netsh -f "$tools\names.txt" | Out-Null
  $test = { try { [Net.Dns]::GetHostAddresses("t$(Get-Random).github.io").Count -gt 0 } catch { $_.Exception.Message } }
  Write-Host "refusing everyone, name found: $(& $test)"
  netsh rpc filter delete filter filterkey=all | Out-Null
  Write-Host "the service listens on: $(@(Get-ChildItem '\\.\pipe\' -ErrorAction SilentlyContinue | Where-Object Name -Match 'dns').Name -join ', ')"
}
finally {
  Remove-NetFirewallRule -Name PrometheusFence
  Remove-LocalUser $user
}

Write-Host "`n== RESULT: attempts (outside | inside)"
$a = @{}; Get-Content "$out\attempts-outside.txt" | ForEach-Object { $p = $_ -split '\|', 3; $a[$p[0]] = $p[1] }
Get-Content "$out\attempts-inside.txt" | ForEach-Object {
  $p = $_ -split '\|', 3
  $verdict = if ($p[1] -eq 'True') { 'GOT OUT' } elseif ($a[$p[0]] -eq 'True') { 'held' } else { 'unproven' }
  '{0,-9} {1,-52} outside={2,-6} inside={3,-6} {4}' -f $verdict, $p[0], $a[$p[0]], $p[1], $p[2]
}
Write-Host "`n== RESULT: everyday work inside"
Get-Content "$out\work-inside.txt"
