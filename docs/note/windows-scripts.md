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

- Absorbed (2026-12-25): rust-crossplatform-app 1.2.0 `platform-practices.md`, Windows

### 2. An installer run by `irm | iex` must not call `exit`, and must check native exit codes

Under `iex` the script runs in the user's own session: `exit` closed the window before the error could
be read, so use `throw`. A native program that exits non-zero does not throw, so a failed `init` or
uninstall was reported as a success until `$LASTEXITCODE` was checked (`1f152e1`; audit IN-4, IN-6).
Checked in Windows PowerShell 5.1 and PowerShell 7, old script against new.

The same session also keeps the script's functions and `$ErrorActionPreference` afterwards. This was
read from the code and is not fixed (backlog IN-11).

- Absorbed (2026-12-25): rust-crossplatform-app 1.2.0 `platform-practices.md`, Windows

### 3. A path relative to `%~dp0` needs an absolute fallback for a target on another drive

Lesson 1 says to write a path relative to the script. Between two drives no relative path exists: the
path library returned the absolute one, and `"%~dp0C:\..."` fails with a path syntax error. Every package
and script launcher was broken when the launcher folder was on another drive than the programs
(`e149ae6`, backlog LA-6). Write the absolute path alone in that case, with `%` doubled, and make the
code that recognizes its own launchers accept that form too.

Checked with a real install, update and delete across drives. Not tested: a non-ASCII absolute path,
which the code page can still garble.

- Sent (2026-12-28) → rust-crossplatform-app: corrects the `%~dp0` advice in `references/windows.md`

## Cases

- [2026-12-19 audit](../audit/2026-12-19-full-codebase-audit.md): IN-4, IN-5, IN-6
- [Backlog](../plan/BACKLOG.md): UN-1, UN-2, IN-11, LA-6
