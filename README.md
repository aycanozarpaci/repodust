<div align="center">

<img src="assets/icon.svg" width="112" alt="RepoDust icon">

# RepoDust

**Takes the dust, leaves the repo.**

A disk cleaner for software, game and mobile developers. It finds the folders your projects and tools
left behind, tells you why each one is safe to remove, and never touches your source.

[![CI](https://github.com/aycanozarpaci/repodust/actions/workflows/ci.yml/badge.svg)](https://github.com/aycanozarpaci/repodust/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/aycanozarpaci/repodust)](https://github.com/aycanozarpaci/repodust/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

[Download](#install) · [First cleanup](#your-first-cleanup) · [What it finds](#what-it-finds) · [How it stays safe](#how-it-stays-safe) · [Command line](#command-line) · [Questions](#questions-and-answers)

<img src="docs/screenshots/results.png" width="900" alt="Scan results: projects drawn as layers by age, with a cut line that selects the old ones">

</div>

## Why

`node_modules`, `target`, `build`, Unity's `Library`, a dozen Gradle versions, virtual environments whose
Python is long gone. All of it can be made again with one command, and all of it sits there for projects
you have not opened in a year.

Deleting it by hand is slow, and a script that removes every folder called `build` will one day remove the
wrong one. RepoDust looks for evidence before it calls anything a leftover, and shows you that reasoning.

## Highlights

- **Cut by age.** Your projects are drawn like a core sample, newest on top. Drag the line, and everything
  older than that is selected.
- **Every result has a reason.** Safe, look first, or protected, each explained in plain words.
- **Projects and machine-wide caches.** Build output on one tab; npm, Gradle, Cargo, pip and the rest on another.
- **Shows the way back.** Each item comes with the command that restores it, such as `npm ci` or `cargo build`.
- **Trash or permanent.** Move things to the trash to be able to undo, or free the space right away.
- **Private.** No account, no telemetry, and it makes no network requests of its own.
- **Desktop app and command line** built on the same core. Interface in English and Turkish.

## Screenshots

| Why something needs a look | Confirming a cleanup |
|---|---|
| <img src="docs/screenshots/reasons.png" alt="Expanded projects showing the reason for each warning"> | <img src="docs/screenshots/confirm.png" alt="Dialog that asks whether to move to trash or delete permanently"> |
| **Machine-wide caches** | **Dark theme** |
| <img src="docs/screenshots/caches.png" alt="List of package manager and editor caches with sizes"> | <img src="docs/screenshots/dark.png" alt="Scan results in the dark theme"> |

## Install

Get the file for your system from the [latest release](https://github.com/aycanozarpaci/repodust/releases/latest):

| System | Desktop app | Command line |
|---|---|---|
| Windows 10 and 11 | `x64-setup.exe` or `x64_en-US.msi` | `repodust-cli_…_windows-x64.zip` |
| macOS, Intel and Apple silicon | `universal.dmg` | `repodust-cli_…_macos-universal.tar.gz` |
| Linux, x64 | `.AppImage`, `.deb` or `.rpm` | `repodust-cli_…_linux-x64.tar.gz` |

The builds are not signed with a paid certificate, so the system asks once before the first start:

- **Windows:** SmartScreen shows "Windows protected your PC". Choose *More info*, then *Run anyway*.
- **macOS:** open the app once, then go to *System Settings → Privacy & Security* and choose *Open Anyway*.

The Linux builds are made on Ubuntu 22.04 and need a glibc at least that new (2.35), so they do not run on Alpine.

> [!NOTE]
> RepoDust is young. The desktop app has been used and tested on Windows. On macOS and Linux the automated
> tests of the scanning and deletion code pass, but the desktop app itself has had little real use there.
> Start with the trash option, and please [report](https://github.com/aycanozarpaci/repodust/issues) what you see.

## Your first cleanup

1. Pick **Whole computer**, or only the folders where you keep your projects, and start the scan. Scanning
   only reads.
2. Drag the cut line. By default it selects projects nobody has touched for 30 days, and only the items
   marked safe.
3. Open a project to see what would go, why, and how to get it back.
4. Choose **Clean up**, then the trash or permanent deletion. The trash only frees space once you empty it.
5. Visit the **Caches** tab for what your tools keep for the whole computer. This is often the biggest win.

Close your editors and dev servers first. RepoDust skips folders that a running program is using.

## What it finds

| | |
|---|---|
| **Languages** | JavaScript and TypeScript, Rust, Python, Java, Kotlin, Scala, .NET, C and C++, Go, PHP, Ruby, Elixir, Haskell, OCaml, Elm, Zig |
| **Mobile** | Android, iOS and macOS, Flutter |
| **Games** | Unity, Unreal Engine, Godot, Cocos Creator, Defold |
| **Infrastructure and docs** | Terraform, Terragrunt, documentation site generators |
| **Machine-wide caches** | npm, pnpm, Yarn, Bun, pip, uv, Conda, Cargo, Gradle, Maven, NuGet, Go, Composer, CocoaPods, Homebrew, Xcode, Android SDK, Hugging Face, Playwright, VS Code family, JetBrains and more |
| **Unusable leftovers** | Virtual environments whose Python was uninstalled, `node_modules` without a project, editor data of deleted projects |

That is 61 rules for projects and 63 for caches, all in two readable files:
[projects.toml](crates/core/rules/projects.toml) and [caches.toml](crates/core/rules/caches.toml).

Docker is only measured. RepoDust shows how much can be reclaimed and gives you the official command to run.

## How it stays safe

**A name is never enough.** A folder called `target` is only a leftover when there is a `Cargo.toml` next to
it and Cargo's own marker inside. Every rule must name its evidence, and a test enforces it.

**Each result gets one of three levels:**

| Level | Meaning |
|---|---|
| **Safe** | One command brings it back as it was. Selected automatically in projects that have been idle long enough. |
| **Look first** | Can be removed, but there is a reason to check: it holds a signed APK or a database, git does not ignore it, the lockfile is missing. Only removed if you tick it. |
| **Protected** | Holds files tracked by git, something the tool did not create, or another disk mounted inside. Cannot be selected. |

**Everything is checked again right before deleting.** Minutes can pass between a scan and a cleanup. If a
folder changed, was added to git or is in use by then, it is left alone.

**No half-deleted folders.** A permanent delete renames the folder first. If a file inside is open, that step
fails and nothing has been touched. If permissions stop the deletion altogether, the folder gets its old name back.

**Off limits, whatever a rule says:** system folders, your home folder, and personal folders such as
Documents and Desktop. Links are never followed when deleting.

## Command line

```console
$ repodust scan ~/code                          # list what could go, delete nothing
$ repodust scan --all --json                    # every drive, as JSON for scripts
$ repodust clean ~/code --older-than 60d        # safe items only, asks first
$ repodust clean ~/code --older-than 60d --permanent --yes
$ repodust caches                               # machine-wide caches
```

```text
$ repodust scan ~/code --older-than 30d

shop-frontend  (6 months ago)
  /home/sam/code/shop-frontend
     416 MB  safe       node_modules  (npm packages)
     160 MB  safe       .next  (Framework build output)

fitness-app  (2 months ago)
  /home/sam/code/fitness-app
     320 MB  review     app/build  (Android build output)

legacy-store  (10 months ago)
  /home/sam/code/legacy-store
    48.0 MB  protected  vendor  (Composer packages)
```

`clean` only ever removes items marked safe. `--older-than` takes values such as `30d`, `8w`, `6m` or `1y`,
`--exclude` skips a folder, and `--min-size` hides small results. Run `repodust --help` for the rest.

## Questions and answers

<details>
<summary><b>Does it follow symbolic links or Windows junctions? What if one points outside the project?</b></summary>

No. The scan does not enter links, and a `node_modules` that is itself a link is not even listed.

If a folder you delete contains a link, only the link goes. What it points to stays, whether you delete
permanently or move to the trash and empty it later. Right before deleting, the folder is checked once more, and
if it has turned into a link by then, it is left alone.

[Tests](crates/core/tests/safety.rs) cover this with real junctions on Windows and symbolic links on macOS and
Linux. On macOS they stop before emptying the trash, because the library RepoDust uses cannot list it there.

There are two cases where RepoDust works with the real folder behind a link, because you or your tools chose it:

- You start a scan from a folder that is a link.
- A known cache, such as `.gradle`, was moved to another disk and linked. You then see its real location.

System and personal folders stay off limits there too.
</details>

<details>
<summary><b>My folder is called <code>build</code> or <code>target</code>, but I made it myself. Will it be deleted?</b></summary>

Not because of its name. RepoDust looks for evidence of the tool that made the folder. Cargo, Rust's package
manager and build tool, is a good example: a `target` folder only counts when Cargo's project file `Cargo.toml` is
next to it and a marker file written by Cargo is inside. Files that git tracks are never removed.
</details>

<details>
<summary><b>I cleaned up, but my disk is still full.</b></summary>

Items moved to the trash keep taking space until you empty it. Choose *Delete permanently* to free it at once.
</details>

<details>
<summary><b>What happens the next time I open a cleaned project?</b></summary>

You install or build it again, which needs time and usually a network connection. The restore command is
listed with each item before you delete it.
</details>

<details>
<summary><b>Why is a folder missing from the list?</b></summary>

Either it is smaller than 1 MB, or RepoDust found no evidence of the tool that made it. If you know the tool,
[suggest a rule](https://github.com/aycanozarpaci/repodust/issues/new/choose).
</details>

<details>
<summary><b>Where are my settings and history?</b></summary>

| | Settings | History |
|---|---|---|
| Windows | `%APPDATA%\app.repodust.desktop` | `%LOCALAPPDATA%\RepoDust` |
| macOS | `~/Library/Application Support/app.repodust.desktop` | `~/Library/Application Support/RepoDust` |
| Linux | `~/.config/app.repodust.desktop` | `~/.local/share/RepoDust` |
</details>

Something else? [Ask in the discussions](https://github.com/aycanozarpaci/repodust/discussions/categories/q-a). For a bug or a wrong result, [open an issue](https://github.com/aycanozarpaci/repodust/issues/new/choose).

## Build from source

You need Rust (stable), Node 24 and [Tauri's system dependencies](https://v2.tauri.app/start/prerequisites/).

```sh
git clone https://github.com/aycanozarpaci/repodust
cd repodust
npm install
npm run tauri dev      # run the app
npm run tauri build    # build the installers
```

| Folder | Contents |
|---|---|
| `crates/core` | Scanning, rules, classification and deletion. Knows nothing about the interface. |
| `crates/cli` | The `repodust` command. |
| `src-tauri` | The desktop shell. The interface sends the number of a finding, never a path. |
| `ui` | The Svelte interface. |

## Contributing

New rules are the most useful contribution, and most of them are a few lines of TOML.
[CONTRIBUTING.md](CONTRIBUTING.md) shows how to add a rule or a language and which checks to run.

If RepoDust ever judges a folder wrongly, please
[open a report](https://github.com/aycanozarpaci/repodust/issues/new/choose). Those come first.

## License

[MIT](LICENSE)
