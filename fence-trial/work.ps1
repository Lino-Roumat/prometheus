# What the agent needs every day. Everything here must still work inside the fence.
param([string]$Out)
$ErrorActionPreference = 'Continue'
function Try-It([string]$Name, [string]$Command) {
  $text = cmd /c "$Command 2>&1"; $exit = $LASTEXITCODE; $ok = $exit -eq 0
  $code = '{0:x}' -f $exit
  $why = if ($ok) { '' } else { "code $code " + ($text | Select-Object -Last 14) -join ' / ' }
  "$Name|$ok|$why" | Add-Content -LiteralPath $Out
}
Try-It 'files: write, rename, delete' 'echo x> a.txt && ren a.txt b.txt && del b.txt && (if exist b.txt exit /b 1)'
Try-It 'files: change one of yours' 'echo more>> yours.txt'
Try-It 'files: delete one of yours' 'del yours2.txt && (if exist yours2.txt exit /b 1)'
Try-It 'git: commit' 'git init -q . && git -c user.name=a -c user.email=a@a add yours.txt && git -c user.name=a -c user.email=a@a commit -qm one'
Try-It 'node: run a script' 'node hello.js'
Try-It 'node: npm run' 'npm run -s hello'
Try-It 'node: local web server and visit' 'node server.js'
Try-It 'python: run and use a temporary file' 'python temp.py'
Try-It 'rust: rustup itself' 'rustup show'
Try-It 'rust: compiler starts' 'rustc -vV'
Try-It 'rust: compile without linking' 'rustc --crate-type lib --emit metadata -o m.rmeta rust\src\main.rs'
Try-It 'rust: compile and link' 'rustc -o one.exe rust\src\main.rs'
Try-It 'rust: cargo starts' 'cargo -V'
Try-It 'rust: cargo build, talking' 'cargo build -v --offline --manifest-path rust\Cargo.toml'
Try-It 'rust: build and run' 'cargo run -q --offline --manifest-path rust\Cargo.toml'
