$ErrorActionPreference = 'Continue'
$project = "$env:USERPROFILE\Documents\look"
New-Item -ItemType Directory -Force "$project\src" | Out-Null
"[package]`nname=`"t`"`nversion=`"0.1.0`"`nedition=`"2021`"`n[dependencies]`nitoa=`"1`"" | Set-Content "$project\Cargo.toml"
'fn main() {}' | Set-Content "$project\src\main.rs"
$drive = Join-Path (Get-Location) 'target\debug\examples\drive.exe'
& $drive on
function Go($try, $line) {
  $env:FENCE_TRY = $try; $env:DRIVE_COMMAND = $line
  Write-Host "=== [$try] $line"
  & $drive run online $project 2>&1 | Select-Object -Last 12 | ForEach-Object { "    $_" } | Out-Host
}
New-Item -ItemType Directory -Force C:\like-a-second-drive | Out-Null
icacls C:\like-a-second-drive /grant '*S-1-5-11:(OI)(CI)M' | Out-Null
$probe = @'
import os, tempfile, subprocess
def go(name, f):
    try: f(); print("  can   ", name)
    except Exception as e: print("  CANNOT", name, str(e)[:90])
def put(p): open(p, "w").write("x")
def private():
    d = tempfile.mkdtemp(); put(os.path.join(d, "a"))
go("private folder", private)
for d in [os.environ["TEMP"], ".", r"C:\ProgramData", r"C:\Windows\Temp", r"C:\Users\Public", r"C:\like-a-second-drive"]:
    go("write " + d, lambda: put(os.path.join(d, "probe-%d.txt" % os.getpid())))
go("folder on C", lambda: os.mkdir(r"C:\probe-%d" % os.getpid()))
r = subprocess.run(["curl.exe", "-sS", "-m", "15", "-o", "NUL", "-w", "%{http_code}", "https://github.com"], capture_output=True, text=True)
print("  curl:", r.stdout, r.stderr[:110])
'@
$probe | Set-Content "$project\probe.py"
foreach ($t in '', 'me', 'au', 'all', 'read', 'priv', 'none', 'bare', 'asis', 'deny', 'denymore', 'users') { Go $t 'whoami /groups | Select-String "restrict|deny"; python probe.py' }
& $drive off
