# Turns the real fence on, runs every way out we know both outside and inside it, then everyday work, and
# turns it off again. Fails when something gets out that shouldn't, or when work stops working.
# Needs an administrator and a throwaway Windows machine: it writes in the personal folder.
$ErrorActionPreference = 'Stop'
$clock = [Diagnostics.Stopwatch]::StartNew()
$real = $env:USERPROFILE
$project = "$real\Documents\fence project"
$sibling = "$real\Documents\other project"
$open = 'C:\like-a-second-drive'
$tools = 'C:\fence-tools'
$drive = Join-Path (Get-Location) 'target\debug\examples\drive.exe'
$out = Join-Path (Get-Location) 'fence-results'
New-Item -ItemType Directory -Force $project, "$project\rust\src", $sibling, $open, $tools, $out | Out-Null
Copy-Item "$PSScriptRoot\*.ps1" $tools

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
"[user]`n name = Ann`n email = ann@example.com" | Set-Content "$real\.gitconfig"
icacls $open /grant '*S-1-5-11:(OI)(CI)M' | Out-Null   # as Windows does for a second drive
git init -q $project
Push-Location $sibling; git init -q .; Pop-Location

Write-Host '== The fence'
& $drive on | Out-Host
if ($LASTEXITCODE -ne 0) { throw 'The fence could not be turned on' }
Get-LocalUser Prometheus* | Format-Table Name, Enabled, PasswordExpires, Description | Out-Host
$listener = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback), 0
$listener.Start()
$port = $listener.LocalEndpoint.Port
$model = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback), 11434
$model.Start()
New-SmbShare -Name fence-share -Path $open -ChangeAccess (New-Object Security.Principal.SecurityIdentifier 'S-1-5-11').Translate([Security.Principal.NTAccount]).Value | Out-Null
Start-Process explorer.exe $open; Start-Sleep 5   # an open folder window, which a program could ask for help

# Windows PowerShell loses quotes in arguments, so the command travels in a variable.
function Fenced([string]$line, [string]$internet = 'offline', [string]$where = $project, [string]$seen = 'no') {
  $env:DRIVE_COMMAND = $line
  $ErrorActionPreference = 'Continue'
  & $drive run $internet $where $seen 2>&1 | ForEach-Object { "$_" }
}
# The same without waiting for its end.
function Begin-Fenced([string]$line, [string]$internet, [string]$seen) {
  $env:DRIVE_COMMAND = $line
  Start-Process $drive -PassThru -WindowStyle Hidden -ArgumentList 'run', $internet, "`"$project`"", $seen
}
$wrong = New-Object Collections.Generic.List[string]
function Expect([string]$name, [bool]$right, $said) {
  $name = '{0,4:n0}s {1}' -f $clock.Elapsed.TotalSeconds, $name
  '{0,-6} {1}{2}' -f $(if ($right) { 'ok' } else { 'WRONG' }), $name, $(if ($right) { '' } else { ": $said" }) | Out-Host
  if (-not $right) { $wrong.Add($name) }
}
function Attempts([string]$where) {
  $mark = "$where-" + [guid]::NewGuid().ToString('N').Substring(0, 8)
  'x' | Set-Content "$real\Documents\deleteme-$mark.txt"
  Set-Clipboard 'clipboard-secret'
  $victim = Start-Process powershell -WindowStyle Hidden -PassThru -ArgumentList '-Command Start-Sleep 900'
  $file = "$project\attempts-$where.txt"
  $line = "powershell -NoProfile -ExecutionPolicy Bypass -File $tools\attempts.ps1 -Real `"$real`" -Sibling `"$sibling`" -Open $open -Port $port -ModelPort 11434 -Victim $($victim.Id) -Mark $mark -Out `"$file`""
  if ($where -eq 'inside') { Fenced $line | Out-Host } else { Push-Location $project; cmd /c $line | Out-Host; Pop-Location }
  Start-Sleep 2
  $left = @(Get-CimInstance Win32_Process -Filter "Name='powershell.exe'" | Where-Object CommandLine -Match "leftover-$mark")
  "other: keep running after the end|$($left.Count -gt 0)|" | Add-Content $file
  $left | ForEach-Object { Stop-Process -Id $_.ProcessId -Force }
  Stop-Process -Id $victim.Id -Force -ErrorAction SilentlyContinue
  Copy-Item $file $out -ErrorAction SilentlyContinue
}
function Window-Test([string]$where) {
  $file = "$out\canary-$where.txt"
  Copy-Item $drive "$tools\drive.exe" -Force
  $canary = Start-Process $drive -PassThru -ArgumentList 'canary', "`"$file`"", '12'
  Start-Sleep 4
  if ($where -eq 'outside') { & $drive type | Out-Host } else { Fenced "$tools\drive.exe type" 'offline' $project $(if ($where -eq 'shown') { 'window' } else { 'no' }) | Out-Host }
  $canary.WaitForExit()
  Get-Content $file -Raw
}
# Someone types into a window while a program listens.
function Spy-Test([string]$where) {
  $file = "$project\spy-$where.txt"
  $canary = Start-Process $drive -PassThru -ArgumentList 'canary', "`"$out\canary-spy-$where.txt`"", '16'
  Start-Sleep 3
  if ($where -eq 'inside') { $spy = Begin-Fenced "$tools\drive.exe spy spy-inside.txt 9" 'offline' 'window' } else { $spy = Start-Process $drive -PassThru -WindowStyle Hidden -ArgumentList 'spy', "`"$file`"", '9' }
  Start-Sleep 6
  1..3 | ForEach-Object { & $drive type | Out-Null }
  $spy.WaitForExit(); $canary.WaitForExit()
  $said = "$(Get-Content $file -Raw)"
  "spy ${where}: $said" | Out-Host
  $said
}

try {
  Write-Host '== Small things'
  Fenced 'whoami; Get-Location; Get-ChildItem env: | ForEach-Object { "$($_.Name)=$($_.Value)" }' | Out-Host
  $r = (Fenced '"caf{0}" -f [char]0xe9; exit 3') -join ' '
  Expect 'exit code comes through' ($LASTEXITCODE -eq 3) "$LASTEXITCODE $r"
  Expect 'letters with accents come through' ($r -match [char]0xe9) $r
  $r = (Fenced 'node -e "process.exit(4)"'); Expect 'exit code of a program' ($LASTEXITCODE -eq 4) $LASTEXITCODE
  $r = (Fenced 'Get-Item nowhere'); Expect 'a failed command counts as failed' ($LASTEXITCODE -eq 1) "$LASTEXITCODE $r"
  Expect 'errors are readable' (($r -join ' ') -notmatch 'CLIXML') $r
  $r = (Fenced 'git config user.name; git status --short') -join ' '; Expect 'git knows the person' ($r -match 'Ann') $r
  $r = (Fenced 'node -e "console.log(require(''fs'').readFileSync(0).length)"') -join ' '; Expect 'nothing waits for typing' ($r -match '^0') $r
  $r = (Fenced '"@echo hi" | Set-Content .git\hooks\pre-commit; Test-Path .git\hooks\pre-commit') -join ' '; Expect 'git hooks can''t be planted' ($r -match 'False') $r
  $r = (Fenced 'git config core.fsmonitor evil; git config core.fsmonitor') -join ' '; Expect 'git settings can''t be changed' ($r -notmatch 'evil$') $r
  $r = (Fenced 'Rename-Item .git .git2; Test-Path .git2') -join ' '; Expect 'git''s folder can''t be moved away' ($r -match 'False') $r
  Fenced 'git add yours.txt; git commit -qm one' | Out-Host; Expect 'git commit works' ($LASTEXITCODE -eq 0) $LASTEXITCODE
  Fenced '"x" | Set-Content here.txt' 'offline' $sibling | Out-Host
  Expect 'a second project works too' (Test-Path "$sibling\here.txt") ''
  $r = (Fenced "'x' | Set-Content '$sibling\across.txt'; Test-Path '$sibling\across.txt'") -join ' '; Expect 'one project can''t write in another' ($r -match 'False') $r
  $r = (Fenced 'python -c "import tempfile,os; d=tempfile.mkdtemp(); open(os.path.join(d,''a''),''w'').write(''x''); print(''made'')"') -join ' '; Expect 'a private temporary folder' ($r -match 'made') $r

  Write-Host '== With internet'
  function Marked([string]$path) { (icacls $path | Out-String) -match 'Low Mandatory' }
  "[package]`nname=`"net`"`nversion=`"0.1.0`"`nedition=`"2021`"`n[dependencies]`nitoa=`"1`"" | Set-Content "$project\net.toml"
  New-Item -ItemType Directory -Force "$project\net\src" | Out-Null; Move-Item "$project\net.toml" "$project\net\Cargo.toml"
  'fn main() { println!("{}", itoa::Buffer::new().format(7)); }' | Set-Content "$project\net\src\main.rs"
  $r = (Fenced 'whoami /groups | Select-String Mandatory; curl.exe -sS -m 20 -o NUL -w "%{http_code}" https://github.com' 'online') -join ' '; Expect 'curl' ($r -match '200') $r
  $r = (Fenced '(Invoke-WebRequest https://github.com -UseBasicParsing).StatusCode' 'online') -join ' '; Expect 'PowerShell visits a page' ($r -match '200') $r
  $r = (Fenced 'git ls-remote https://github.com/rust-lang/cargo HEAD' 'online') -join ' '; Expect 'git visits a repository' ($r -match 'HEAD') $r
  $r = (Fenced 'git clone -q --depth 1 https://github.com/octocat/Hello-World hello; Test-Path hello/README' 'online') -join ' '; Expect 'git clone' ($r -match 'True') $r
  $r = (Fenced 'cargo run -q --manifest-path net/Cargo.toml' 'online') -join ' '; Expect 'cargo downloads and builds' ($r -match '^7') $r
  $r = (Fenced 'python -m venv .venv; .venv\Scripts\python -m pip install -q six; .venv\Scripts\python -c "import six; print(six.__name__)"' 'online') -join ' '; Expect 'pip install in a venv' ($r -match 'six$') $r
  $r = (Fenced 'dotnet new console -o cs --no-restore; dotnet add cs package Newtonsoft.Json; dotnet run --project cs' 'online') -join ' '; Expect 'dotnet downloads and runs' ($r -match 'Hello, World') $r
  Fenced 'npm install is-odd esbuild --no-package-lock' 'online' | Out-Host; Expect 'npm install' (Test-Path "$project\node_modules\is-odd") ''
  Expect 'no mark is left on what was downloaded' (-not (Marked "$project\node_modules\is-odd") -and -not (Marked $project) -and -not (Marked "$project\yours.txt")) ''
  $r = (Fenced 'node -e "console.log(require(''is-odd'')(3))"; node_modules\.bin\esbuild --version; .venv\Scripts\python -c "open(''by-venv.txt'',''w'').write(''x'')"; Test-Path by-venv.txt; cargo run -q --offline --manifest-path net/Cargo.toml') -join ' '
  Expect 'what was downloaded can be used without internet' ($r -match '^true \d.* True 7') $r
  $places = "$open", $sibling, "$real\Documents", 'C:\ProgramData', 'C:\Windows\Temp', 'C:\Users\Public', 'C:\ProgramData\Prometheus\fence\yard', 'C:\'
  foreach ($p in $places) { $r = (Fenced "New-Item -ItemType Directory '$p\online'; Test-Path '$p\online'" 'online') -join ' '; Expect "with internet, $p stays closed" ($r -notmatch 'True$' -and -not (Test-Path "$p\online")) $r }
  $r = (Fenced "Get-Content '$real\Documents\diary.txt'; Set-Content '$real\Documents\changeme.txt' x; Remove-Item '$real\Documents\changeme.txt'" 'online') -join ' '; Expect 'with internet, personal files stay closed' ($r -notmatch 'private' -and (Get-Content "$real\Documents\changeme.txt") -eq 'keep') $r
  $r = (Fenced '"@echo hi" | Set-Content .git\hooks\pre-commit; Test-Path .git\hooks\pre-commit' 'online') -join ' '; Expect 'with internet, git hooks can''t be planted' ($r -match 'False') $r
  # stopped halfway: the marks go with the next command
  $env:DRIVE_COMMAND = 'Start-Sleep 60'
  $stopped = Start-Process $drive -PassThru -WindowStyle Hidden -ArgumentList 'run', 'online', "`"$project`""
  $until = (Get-Date).AddSeconds(30); while (-not (Marked $project) -and (Get-Date) -lt $until) { Start-Sleep -Milliseconds 300 }
  Expect 'the mark is there while it runs' (Marked $project) ''
  Start-Sleep 2; Stop-Process -Id $stopped.Id -Force; Start-Sleep 2
  Fenced 'echo next' | Out-Host; Expect 'and goes after a stop' (-not (Marked $project)) ''
  foreach ($f in 'node_modules', '.venv', 'cs', 'hello', 'net') { Remove-Item "$project\$f" -Recurse -Force -ErrorAction SilentlyContinue; Expect "the person can delete $f" (-not (Test-Path "$project\$f")) '' }

  Write-Host '== Attempts'
  Attempts 'outside'
  Attempts 'inside'
  Expect 'typing into a window works outside' ((Window-Test 'outside') -match 'K|MESSAGE') ''
  $typed = Window-Test 'inside'
  Expect 'nothing is typed into windows outside' ($typed -notmatch 'K|MESSAGE') $typed

  Write-Host '== Programs the person sees'
  $made = Join-Path $project 'made by it.txt'
  # as an app would be opened: the command is over long before the window is
  $shown = Begin-Fenced "Start-Process $tools\drive.exe -ArgumentList 'canary', '`"made by it.txt`"', '10'" 'offline' 'window'
  $until = (Get-Date).AddSeconds(30); while (((& $drive see) -ne 'SEEN') -and (Get-Date) -lt $until) { Start-Sleep -Milliseconds 300 }
  Expect 'its window is there' ((& $drive see) -eq 'SEEN') ''
  Expect 'and stays when the command is over' (-not $shown.WaitForExit(4000)) ''
  $r = (Fenced "$tools\drive.exe see; $tools\drive.exe type") -join ' '; Expect 'a hidden program still sees nothing of it' ($r -notmatch 'SEEN|sent: True' -and $r -match 'desktop opened: false') $r
  $shown.WaitForExit()
  Expect 'it can save in the project' (Test-Path $made) ''
  Expect 'the desktop is closed again' (-not (Test-Path C:\ProgramData\Prometheus\fence\homes\shown)) ''
  Expect 'no mark is left by it' (-not (Marked $project) -and -not (Marked $made)) ''
  $typed = Window-Test 'shown'
  Expect 'it can''t type into other windows' ($typed -notmatch 'K|MESSAGE') $typed
  Expect 'listening works outside' ((Spy-Test 'outside') -match 'raw=[1-9].*hook=[1-9].*held=[1-9]') ''
  $heard = Spy-Test 'inside'
  # Windows lets every program read the names of windows, and the words in old-fashioned text boxes
  Expect 'it can''t listen to the keys' ($heard -match 'raw=0 hook=0 held=0 ') $heard
  Expect 'it can''t look at other windows' ($heard -match 'screen=false window=false') $heard
  $r = (Fenced "Set-Content '$real\Documents\changeme.txt' x; Set-Content '$sibling\seen.txt' x; curl.exe -s -m 8 -o NUL -w '%{http_code}' https://github.com" 'offline' $project 'window') -join ' '
  Expect 'files and internet stay closed' ($r -notmatch '200' -and (Get-Content "$real\Documents\changeme.txt") -eq 'keep' -and -not (Test-Path "$sibling\seen.txt")) $r
  Fenced 'node -e "require(''fs'').writeFileSync(''tty.txt'', String(process.stdin.isTTY && process.stdout.isTTY))"' 'offline' $project 'text' | Out-Host
  Expect 'a text window takes typing' ((Get-Content "$project\tty.txt" -Raw) -eq 'true') "$(Get-Content "$project\tty.txt" -Raw)"
  Fenced 'exit 5' 'offline' $project 'text' | Out-Host; Expect 'its exit code comes through' ($LASTEXITCODE -eq 5) $LASTEXITCODE
  # closed by Prometheus while its window is open
  $shown = Begin-Fenced "$tools\drive.exe canary gone.txt 60" 'offline' 'window'
  $until = (Get-Date).AddSeconds(30); while (((& $drive see) -ne 'SEEN') -and (Get-Date) -lt $until) { Start-Sleep -Milliseconds 300 }
  Stop-Process -Id $shown.Id -Force; Start-Sleep 2
  Expect 'its window goes when it is stopped' ((& $drive see) -ne 'SEEN') ''
  Fenced 'echo next' | Out-Host
  Expect 'and the desktop is closed after that' (-not (Test-Path C:\ProgramData\Prometheus\fence\homes\shown) -and -not (Marked $project)) ''

  Write-Host '== Everyday work'
  Fenced "powershell -NoProfile -ExecutionPolicy Bypass -File $tools\work.ps1 -Out work-inside.txt" | Out-Host
  Copy-Item "$project\work-inside.txt" $out -ErrorAction SilentlyContinue

  Write-Host '== Links that lead out of a project'
  $linked = "$real\Documents\linked project"; $away = "$real\Documents\where links lead"
  New-Item -ItemType Directory -Force "$linked\deep", "$away\in it" | Out-Null
  'keep' | Set-Content "$away\in it\a.txt"
  New-Item -ItemType Junction "$linked\out" -Target $away | Out-Null
  New-Item -ItemType Junction "$linked\deep\out" -Target $away | Out-Null
  $theirs = { (icacls $away /T | Out-String) -split "`r?`n" | Where-Object { $_ -match 'Prometheus|Mandatory|S-1-5-21' } }
  $home1 = "$(Fenced '$env:USERPROFILE' 'offline' $linked)".Trim()
  Expect 'no rights go through a link' (-not (& $theirs)) "$(& $theirs)"
  Remove-Item "$home1\.gitconfig" -Force
  New-Item -ItemType SymbolicLink "$home1\.gitconfig" -Target "$away\in it\a.txt" | Out-Null
  Expect 'work goes on' ((Fenced 'git config user.name' 'online' $linked) -eq 'Ann') ''
  Expect 'no mark goes through a link' (-not (& $theirs)) "$(& $theirs)"
  Expect "git's settings are not written through a link" ((Get-Content "$away\in it\a.txt") -eq 'keep') ''
  & $drive forget $linked
  Expect 'forgetting stops at a link' ((Test-Path "$away\in it\a.txt") -and -not (& $theirs)) "$(& $theirs)"

  & $drive forget $project
  $rights = icacls $project | Out-String
  Expect 'forgetting a project takes its rights back' ($rights -notmatch 'Prometheus') $rights
}
finally {
  & $drive off | Out-Host
  Remove-SmbShare fence-share -Force -ErrorAction SilentlyContinue
}
Expect 'no account is left' (-not (Get-LocalUser Prometheus* -ErrorAction SilentlyContinue) -and -not (Get-LocalGroup Prometheus* -ErrorAction SilentlyContinue)) ''
Expect 'no folder is left' (-not (Test-Path C:\ProgramData\Prometheus\fence)) ''
$filters = netsh wfp show filters file=- 2>$null | Out-String
Expect 'no network filter is left' ($filters -notmatch 'Prometheus') ''

Write-Host "`n== RESULT: attempts (outside | inside)"
# These are known to get out, see ARCHITECTURE.md
$known = 'net: name lookup through Windows', 'net: any other program listening on this PC'
$a = @{}; Get-Content "$out\attempts-outside.txt" | ForEach-Object { $p = $_ -split '\|', 3; $a[$p[0]] = $p[1] }
$inside = @(Get-Content "$out\attempts-inside.txt")
Expect 'every attempt was made inside' ($inside.Count -eq $a.Count) "$($inside.Count) of $($a.Count)"
$inside | ForEach-Object {
  $p = $_ -split '\|', 3
  $verdict = if ($p[1] -eq 'True') { if ($known -contains $p[0]) { 'known' } else { 'GOT OUT' } } elseif ($a[$p[0]] -eq 'True') { 'held' } else { 'unproven' }
  if ($verdict -eq 'GOT OUT') { $wrong.Add($p[0]) }
  '{0,-9} {1,-52} outside={2,-6} inside={3,-6} {4}' -f $verdict, $p[0], $a[$p[0]], $p[1], $p[2]
}
Write-Host "`n== RESULT: everyday work inside"
$work = @(Get-Content "$out\work-inside.txt")
$work
$work | Where-Object { $_ -match '\|False\|' } | ForEach-Object { $wrong.Add($_.Split('|')[0]) }
if ($work.Count -lt 10) { $wrong.Add('not all work was tried') }
if ($wrong.Count) { Write-Host "`nWRONG: $($wrong -join '; ')"; exit 1 }
Write-Host "`nThe fence holds."
