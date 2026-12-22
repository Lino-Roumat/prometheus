$ErrorActionPreference = 'Continue'
$project = "$env:USERPROFILE\Documents\look"
New-Item -ItemType Directory -Force "$project\src" | Out-Null
"[package]`nname=`"t`"`nversion=`"0.1.0`"`nedition=`"2021`"`n[dependencies]`nitoa=`"1`"" | Set-Content "$project\Cargo.toml"
'fn main() { println!("{}", itoa::Buffer::new().format(7)); }' | Set-Content "$project\src\main.rs"
@'
import faulthandler, os, sys, tempfile
faulthandler.dump_traceback_later(8, exit=True)
def go(name, f):
    try: print("  can   ", name, f(), flush=True)
    except Exception as e: print("  CANNOT", name, repr(e)[:160], flush=True)
t = tempfile.gettempdir()
go("mkdir", lambda: os.mkdir(os.path.join(t, "plain%d" % os.getpid())))
go("mkdir 700", lambda: os.mkdir(os.path.join(t, "own%d" % os.getpid()), 0o700))
go("write in it", lambda: open(os.path.join(t, "own%d" % os.getpid(), "a"), "w").write("x"))
go("mkdtemp", lambda: tempfile.mkdtemp())
'@ | Set-Content "$project\probe.py"
$drive = Join-Path (Get-Location) 'target\debug\examples\drive.exe'
& $drive on
function Go($how, $line) {
  $env:DRIVE_COMMAND = $line
  Write-Host "=== [$how] $line"
  & $drive run $how $project 2>&1 | Select-Object -Last 14 | ForEach-Object { "    $_" } | Out-Host
}
foreach ($how in 'offline', 'online') {
  Go $how 'whoami /groups | Select-String "Mandatory|Prometheus"; icacls $env:TEMP; python probe.py; icacls $env:TEMP\own* '
}
Go online 'curl.exe -sS -m 15 -o NUL -w "%{http_code}" https://github.com; (Invoke-WebRequest https://github.com -UseBasicParsing).StatusCode; git ls-remote https://github.com/rust-lang/cargo HEAD'
Go online 'cargo run -q'
Go online 'python -m venv .venv; .venv\Scripts\python -m pip install -q six; .venv\Scripts\python -c "import six; print(six.__name__)"'
Go online 'dotnet new console -o cs --no-restore; dotnet add cs package Newtonsoft.Json; dotnet run --project cs'
Go online 'npm install is-odd --no-package-lock; node -e "console.log(require(''is-odd'')(3))"'
Go offline 'node -e "console.log(require(''is-odd'')(3))"; .venv\Scripts\python -c "import six; print(six.__name__)"; cargo run -q --offline'
& $drive off
