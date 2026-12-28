# Shared folders and locks

Several runs of one program that change the same folder at the same time.

### 1. Commands that change the same app folder take one lock for their whole run

`repair --force` during an install of 4000 files removed 670 of them, and `add` still reported success
(`614eb2f`, backlog LK-1). Each command was correct alone. Now every command that changes the folder
takes one lock at its start; a second one says that it waits, and commands that only read do not wait.
With the lock, all 4000 files were there. Use a lock of the operating system: it ends with the process,
however that ends, so a leftover lock file blocks nobody. Windows cannot delete an open file, so a
command that deletes the whole folder waits for the lock and releases it before deleting.

Where locking does not work, the command warns and runs unlocked. Not tested on a network file system.

- Sent (2026-12-28) → wens-dev-principles: a CLI rule beside `cli.shared-database`, which covers only SQLite

### 2. Release a file lock with an explicit unlock, not only by closing the file

On Unix an `flock` is shared with a forked child until that child runs its program. If the program closes
the file in that moment, the lock stays held, and the next attempt to take it is refused. A
download test failed at random for this reason. Next to a test that keeps starting processes it failed
in 12 of 40 runs on Linux, and in 0 of 40 after an `unlock()` before the close (`05d97d1`, backlog TS-3).

Not tested on macOS.

- Sent (2026-12-28) → wens-dev-principles: the same rule as lesson 1, on releasing the lock

## Cases

- [Backlog](../plan/BACKLOG.md): LK-1, TS-3
