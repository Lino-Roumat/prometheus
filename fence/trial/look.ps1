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
foreach ($t in '', 'me', 'au', 'all', 'read', 'priv', 'none', 'deny') { Go $t 'curl.exe -sS -v -m 15 -o NUL https://github.com 2>&1 | Select-String "schannel|HTTP/|error|failed"' }
Go '' 'try { (Invoke-WebRequest https://github.com -UseBasicParsing).StatusCode } catch { $_.Exception.ToString() }'
Go '' 'git ls-remote https://github.com/rust-lang/cargo HEAD; git config --system --list --show-origin | Select-String ssl'
Go '' 'cargo fetch'
Go '' 'python -m pip download --no-deps -d x six'
Go '' 'node -e "fetch(''https://github.com'').then(r=>console.log(r.status))"'
Go '' 'dotnet nuget list source; dotnet new console -o cs --no-restore; dotnet add cs package Newtonsoft.Json'
& $drive off
