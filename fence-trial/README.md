# Trial of the fence

Not part of Prometheus and not meant to be merged. It answers one question from the plan before step 5 starts:
can the programs the coding agent runs be kept inside the project folder, without internet?

The fence has three layers:

1. A Windows account with low rights, made once with an administrator prompt.
2. A narrowed token: a write must also be allowed for an identifier that only the project folder knows.
3. A firewall rule that blocks the internet for that account, and a separate invisible desktop.

`trial.ps1` tries every way out in `attempts.ps1` outside the fence first, then inside, and then checks in `work.ps1`
that everyday tools still work. It runs on GitHub's Windows machine, see `.github/workflows/fence-trial.yml`.
