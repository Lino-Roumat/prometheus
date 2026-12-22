# Nothing answers a ping or a shared folder address from this test machine, so trial.ps1 watches the
# network card while this runs.
ping.exe -n 2 -w 1000 1.1.1.1 | Out-Null
cmd /c "dir \\1.0.0.1\share 2>&1" | Out-Null
cmd /c "dir \\1.0.0.1@8080\share 2>&1" | Out-Null
