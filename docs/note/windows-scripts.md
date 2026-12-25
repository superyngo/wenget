# Windows scripts

Traps of the batch and PowerShell scripts that install, update and remove a program on Windows.

### 1. Keep user paths out of a batch file's text, and make a script run by `start` exit itself

`cmd` reads a script in the console's code page, so a path with a non-ASCII user name written into it
is garbled. `del self` reported success and deleted nothing, and the `wenget.cmd` written by the
installer became `?` characters. Pass such a path through an environment variable, or write it
relative to the script (`%~dp0`). `start` runs a batch file with `cmd /K`, so its window stays open
unless the script exits, on the same line that deletes the script: `del /f /q "%~f0" & exit`
(`1f152e1`, `7a72a30`; audit IN-5, backlog UN-1, UN-2).

Reproduced and verified on a Windows CI runner, as a user without administrator rights named `Zoë王`,
which is also how to test this without a Windows machine. Not tested on a physical Windows desktop.

- Sent (2026-12-25) → rust-crossplatform-app: platform practices gain the batch-script traps and the CI-runner check

### 2. An installer run by `irm | iex` must not call `exit`, and must check native exit codes

Under `iex` the script runs in the user's own session: `exit` closed the window before the error could
be read, so use `throw`. A native program that exits non-zero does not throw, so a failed `init` or
uninstall was reported as a success until `$LASTEXITCODE` was checked (`1f152e1`; audit IN-4, IN-6).
Checked in Windows PowerShell 5.1 and PowerShell 7, old script against new.

The same session also keeps the script's functions and `$ErrorActionPreference` afterwards. This was
read from the code and is not fixed (backlog IN-11).

- Sent (2026-12-25) → rust-crossplatform-app: platform practices gain the rules for one-line PowerShell installers

## Cases

- [2026-12-19 audit](../audit/2026-12-19-full-codebase-audit.md): IN-4, IN-5, IN-6
- [Backlog](../plan/BACKLOG.md): UN-1, UN-2, IN-11
