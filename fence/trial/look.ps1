$ErrorActionPreference = 'Continue'
$project = "$env:USERPROFILE\Documents\look"
New-Item -ItemType Directory -Force "$project\src" | Out-Null
"[package]`nname=`"t`"`nversion=`"0.1.0`"`nedition=`"2021`"`n[dependencies]`nitoa=`"1`"" | Set-Content "$project\Cargo.toml"
'fn main() { println!("{}", itoa::Buffer::new().format(7)); }' | Set-Content "$project\src\main.rs"
@'
import faulthandler, os, sys, tempfile
faulthandler.dump_traceback_later(4, exit=True)
def go(name, f):
    try: print("  can   ", name, f(), flush=True)
    except Exception as e: print("  CANNOT", name, repr(e)[:160], flush=True)
t = tempfile.gettempdir()
go("mkdir", lambda: os.mkdir(os.path.join(t, "plain%d" % os.getpid())))
go("mkdir 700", lambda: os.mkdir(os.path.join(t, "own%d" % os.getpid()), 0o700))
go("write in it", lambda: open(os.path.join(t, "own%d" % os.getpid(), "a"), "w").write("x"))
go("mkdtemp", lambda: tempfile.mkdtemp())
'@ | Set-Content "$project\probe.py"
& { }
$drive = Join-Path (Get-Location) 'target\debug\examples\drive.exe'
& $drive on
function Go($how, $line) {
  $env:DRIVE_COMMAND = $line
  Write-Host "=== [$how] $line"
  & $drive run $how $project 2>&1 | Select-Object -Last 14 | ForEach-Object { "    $_" } | Out-Host
}
foreach ($t in 'no', 'change', 'dac', 'all', 'here', '') {
  $env:FENCE_TRY = $t
  $project = "$env:USERPROFILE\Documents\look-$t"
  New-Item -ItemType Directory -Force $project | Out-Null
  Copy-Item "$env:USERPROFILE\Documents\look\probe.py" $project
  Write-Host "##### $t"
  foreach ($how in 'offline', 'online') { Go $how 'python probe.py; (Get-Acl $env:TEMP).Sddl' }
}
& $drive off
