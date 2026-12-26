# Contributing

Thank you for helping. RepoDust deletes files, so one rule comes before all others: when in doubt, it must
leave the folder alone.

## Checks

```sh
cargo test                                             # core and command line
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
npm test && npm run check                              # interface
```

CI runs the core tests on Windows, macOS and Linux.

## Adding a rule

Rules live in two files under `crates/core/rules/`. The comment at the top of each file explains every field.

- `projects.toml`: leftovers inside a project
- `caches.toml`: caches shared by the whole computer

```toml
[[rule]]
id = "zig.cache"
ecosystem = "zig"
kind = "build"
dirs = [".zig-cache", "zig-out"]
beside_any = ["build.zig"]
title = { tr = "Zig derleme çıktısı", en = "Zig build output" }
rebuild = [{ run = "zig build" }]
```

Before you open a pull request, check that:

- the rule names evidence next to the folder or inside it, because a rule that relies on the name alone fails the tests;
- one command really brings the folder back, or the rule has a `review` text that says what would be lost;
- settings, credentials, databases and things people save by hand are not inside the target. Narrow `dirs` to
  the parts that are made again if they are.

`title` and `review` need both languages. If you do not speak Turkish, repeat the English text and say so in
the pull request.

## Changing how things are deleted

Add a scenario to `crates/core/tests/safety.rs` for every change to scanning, classification or deletion. The
tests build real folders in a temporary directory, clean them, and look at what is left on disk.

One scenario needs permission to mount, so it does not run by default. On Linux:

```sh
cargo test -p repodust-core --test safety --no-run     # prints the path of the test binary
unshare -rm <test binary> --ignored mounted_inside
```

## Adding a language

1. Copy `ui/src/lib/i18n/en.ts` to a new file and translate it. The type check reports missing texts.
2. Add it to `ui/src/lib/i18n/index.ts`, to `Lang` in `ui/src/lib/types.ts` and to the list in `ui/src/views/Settings.svelte`.
3. Rule titles are stored per language as well, in `Text` in `crates/core/src/model.rs`. Open an issue first,
   so we can agree on how to handle rules that are not translated yet.

## Releasing

Set the version in `Cargo.toml`, `package.json` and `src-tauri/tauri.conf.json`, then push a tag such as
`v0.2.0`. The release workflow builds all platforms and attaches the files to a draft release.
