# Trial of the fence

Not part of Prometheus and not meant to be merged. It answers one question from the plan before step 5 starts:
can the programs the coding agent runs be kept inside the project folder, without internet?

The fence has three layers:

1. A Windows account with low rights, made once with an administrator prompt.
2. A narrowed token: a write must also be allowed for an identifier that only the project folder knows.
3. A firewall rule that blocks the internet for that account, and a separate invisible desktop.

`trial.ps1` tries every way out in `attempts.ps1` outside the fence first, then inside, and then checks in `work.ps1`
that everyday tools still work. It runs on GitHub's Windows machine, see `.github/workflows/fence-trial.yml`.

## Result, 22 December 2026 (Windows Server 2025)

- 30 of 33 ways out were blocked, among them every one that touches files.
- Got out: name lookups through the Windows service, ping, and connections to other programs on the same PC. Chosen ports, such as the model app's, can be closed.
- Not proven: web folder addresses, Windows 10 and 11, and a person whose account is not an administrator.
- Files, git, Node, npm, Python and a local web server work inside. A Rust build does not yet.
