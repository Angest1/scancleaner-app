# ScanCleaner on the command line

The same executable as the window (`ScanCleaner.exe`) runs commands when the first argument is one
of them. No window, tray icon or single-instance check is involved, so a command can run while the
app is open. Any other first argument (`--background`, `--relaunch`, ...) starts the app as always.

The help and the messages follow the language of Windows (English or Spanish). The names of the
JSON fields, the CSV columns and the category values never change with the language.

## Commands

```
ScanCleaner.exe scan <drive|folder> [--export <file.csv|file.json>] [--min-size <size>] [--top <N>] [--depth <N>] [--json]
ScanCleaner.exe duplicates <folder> [--min-size <size>] [--export <file.csv|file.json>] [--json]
ScanCleaner.exe clean --profile <id> [--dry-run] [--yes] [--json]
ScanCleaner.exe --version
ScanCleaner.exe --help
```

| Option | Meaning |
|---|---|
| `--export <file>` | Writes the result as CSV (`.csv`, UTF-8 with BOM, opens in Excel with accents) or JSON (`.json`). The file is created new: if it exists, nothing is replaced and the exit code is 3. The folder must exist. |
| `--min-size <size>` | Ignores what is smaller. `4096`, `500KB`, `1.5GB`, `10MiB` (units of 1024). |
| `--top <N>` | Keeps the N biggest entries. Without it: 20 on screen, all in a file or in `--json`. |
| `--depth <N>` | Levels listed under the folder, 1 to 64 (1 by default). |
| `--json` | Prints the result as JSON on the standard output. Human text then goes nowhere. |
| `--profile <id>` | Profile of the scheduled cleanup (the id shown in the app: lowercase letters, digits and hyphens). |
| `--dry-run` | `clean` only lists what it would delete. |
| `--yes` | `clean` really deletes. |

`<drive>` or `<folder>` is a local drive (`C:` or `C:\`) or an existing local folder. Network paths (`\\server\share`),
device paths (`\\.\`, `\\?\`), any `..` component and links to other places are refused (exit 3).

### scan

Uses the saved index when it exists and is current (USN journal, with administrator rights or the
index service); otherwise it scans the folder. The saved index is never written by the command.
Cloud placeholders are listed but never downloaded.

```
ScanCleaner.exe scan C:\Users\me\Downloads --depth 2 --top 10
ScanCleaner.exe scan D: --min-size 100MB --export D-big.csv
ScanCleaner.exe scan C:\Projects --json > projects.json
```

JSON (`schemaVersion` 1): `command`, `target`, `source` (`index` or `scan`), `partial`, `accessDenied`,
`totalBytes`, `allocatedBytes`, `fileCount`, `entries[]`, `exportedTo`.

`accessDenied` counts only the unreadable folders under the folder asked for, and only those that the
data in use remembers: a scan lists them all; a saved index may not keep that list, so a folder
read from the index is reported as complete even if the drive has unreadable folders elsewhere.

### duplicates

Finds files with the same content under a folder (same engine as the Duplicates view: sizes, partial
hash, full hash; protected paths and cloud placeholders are skipped). Nothing is deleted.

```
ScanCleaner.exe duplicates D:\Photos --min-size 1MB --export copies.csv
```

JSON: `command`, `target`, `source`, `partial`, `unreadable`, `wastedBytes`, `groups[]` (`id`, `sizeBytes`,
`wastedBytes`, `members[]` with `path`, `modifiedUtc`, `hardLinks`), `exportedTo`. A file with
`--export` holds one row per copy with the common columns below plus a last column `group` (CSV) or field
`group` (JSON), the number of the group, so the copies of each group can be told apart. Only the exports
of duplicates have it.

### clean

Runs a profile of the scheduled cleanup.

- Without `--yes` it never deletes: it evaluates the profile exactly as a run would and lists what
  it would delete. This holds with any other option and with `--json`.
- `--dry-run` always wins over `--yes`.
- With `--yes` it runs like the Task Scheduler would: same conditions (battery, idle, free space,
  waiting limit), protections, rules and log; if the app is open the run is delegated to it. The
  profile must exist, be valid, be on and not paused, and the scheduled cleanup must be enabled.
  This is deliberate: a profile that is off, paused, or with the scheduled cleanup disabled is **not**
  run from the command line either (exit 1, nothing deleted); turn it on in the app, or use `--dry-run`
  to see what it would do. A game running postpones the run (exit 2). A toast like the
  scheduled one may be shown.
- An unknown or invalid profile is an argument error (exit 3) and nothing is deleted.

```
ScanCleaner.exe clean --profile mantenimiento-semanal
ScanCleaner.exe clean --profile mantenimiento-semanal --yes
ScanCleaner.exe clean --profile mantenimiento-semanal --json
```

## Exported columns

In the app, the Duplicates view keeps its "Export to CSV" button (one line per copy with the group and the
hard links) and adds CSV and JSON of all the copies, or only the marked ones.

CSV and JSON have the same seven fields (`--export`, and Export in the app for the Explorer view,
search results and duplicates):

| CSV column | JSON field | Value |
|---|---|---|
| `path` | `path` | Full path. |
| `name` | `name` | File or folder name. |
| `size_bytes` | `sizeBytes` | Size. |
| `allocated_bytes` | `allocatedBytes` | Size on disk. In the exports of duplicates it is what the index knows; empty in CSV and `null` in JSON when it is not known (it is never estimated). |
| `modified_utc` | `modifiedUtc` | UTC: `2026-01-31 14:05:00` in CSV, `2026-01-31T14:05:00Z` in JSON; empty if unknown. |
| `category` | `category` | `video`, `image`, `audio`, `documents`, `archives`, `executables`, `code`, `other`. |
| `type` | `type` | `folder` or `file`. |

A CSV cell that starts with `=`, `+`, `-` or `@` gets a leading quote so a spreadsheet never runs it.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Done. |
| 1 | Error (a run failed, the profile is off, a file could not be written). |
| 2 | Partial or not completed: some folders or files could not be read; a `clean` run stopped, was postponed by a game, was skipped because another run was in progress or its conditions were not met. |
| 3 | Invalid arguments. Nothing was done. |

## Using it from PowerShell and cmd

`ScanCleaner.exe` is a window application: an interactive PowerShell or cmd does not wait for it, so
`$LASTEXITCODE` and `%ERRORLEVEL%` are not set when the prompt returns, and the output may appear after
the next prompt. To wait for it, or to read its output:

```powershell
# Wait and read the exit code
$p = Start-Process .\ScanCleaner.exe -ArgumentList 'scan','C:\Data','--json' -Wait -PassThru -NoNewWindow
$p.ExitCode

# Reading the output through a pipe also waits for the end
.\ScanCleaner.exe scan C:\Data --json | ConvertFrom-Json
.\ScanCleaner.exe --version | Out-String

# cmd
start /wait "" ScanCleaner.exe scan C:\Data --export out.csv & echo %ERRORLEVEL%
ScanCleaner.exe scan C:\Data | more
```

When the output is not redirected the command attaches to the console of the caller. Launched from
Explorer there is no console and the output is discarded.

TODO: verify in a real Windows 10 and 11 session: output in cmd.exe, PowerShell and Windows Terminal
without redirection, and `clean --yes` with a real profile outside the test sandbox.
