# Agent guide for this plugin

This repository is a plugin for [Soulshale](https://github.com/hthoene/soulshale), a Minecraft
Java server. Before you change anything, read the guide
[Building plugins with an AI agent](https://github.com/hthoene/soulshale/blob/dev/docs/plugins-agents.md).
It explains owners and threads, where to look up events and functions, and the rules below
with examples.

## This plugin

- Kind: native (Rust)
- Oldest Soulshale release supported: `v0.1.0-beta.39+mc26.4.1` (the SDK is pinned to it in
  `Cargo.toml`)
- Build: `cargo build --release`; `scripts/package.sh` writes the `.soul` package
- Test: `cargo test` for the logic; on a local server with
  [soulshale-bots](https://github.com/hthoene/soulshale-bots), with soulshale-placeholders,
  an economy plugin, a skin plugin and players in two worlds
- Licences: after every change of `Cargo.lock` or `rust-toolchain.toml` run
  `scripts/third-party-licenses.py` (Python 3) and commit `THIRD_PARTY_LICENSES`;
  `scripts/package.sh` packs it.
- A port of [SimpleScore](https://github.com/RuiPereiraDev/SimpleScore) (MIT): keep the copyright
  notice in `LICENSE` and the credits in the README.
- No Mojang files in the repository; README pictures show the real plugin.

## Layout

| Where | What |
|---|---|
| `src/lib.rs` | Start and registration, nothing else |
| `src/app.rs`, `src/session.rs` | Shared state; one repeating task per player |
| `src/config.rs` | Typed settings with defaults and `config-version` |
| `src/logic/` | Rules without SDK calls, unit-tested; knows none of the other parts |
| `src/commands/`, `src/events/` | Connection to the game, one file per feature |
| `src/packets.rs`, `src/values.rs` | What goes to the client; where placeholder values come from |
| `src/lookup.rs` | Values of other plugins and the economy, fetched on a thread for each name |
| `src/storage.rs` | The only module that touches files |
| `src/placeholders.rs` | The placeholder API |
| `src/messages.rs`, `src/lang.rs` | Chat texts and missing texts |
| `lang/`, `config.toml`, `boards.toml`, `conditions.toml` | Texts and default config |

A new feature gets a file of its own.

## Code rules

- Everything in the repository is in English: code, names, comments, logs, docs, commit messages.
  Translations in `lang/` are the only exception; English is always there.
- Rust edition 2024; `rust-toolchain.toml` and the SDK tag follow the supported Soulshale release.
- At most 400 lines per file and 80 per function, tests not counted.
- Before handing over: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test`.
- No `unwrap`, `expect` or `panic` outside tests. Return errors and log them so that they can be
  understood.
- Never block the server: files, databases and the internet belong in the background. Hold no lock
  of your own across a call into the server.
- No dupes: take items or money first, check that it worked, then give.
- Unit tests for all logic, and a run on a test server with bots and two worlds.
- Dependencies only when really needed, with a fitting licence, a fixed version and `Cargo.lock` in
  the repository.
- Never: credentials in the code, dead code, copied blocks.

## Rules of the platform

- **Look it up, don't guess.** Check every API in the SDK source or `cargo doc --open`; do not
  assume a Paper API exists.
- **No main thread.** Callbacks run on the owner of their subject with a context valid only
  during the call. Each player's board is updated by a task owned by that player.
- **Only send what changed.** A board is compared with what the client holds (`src/logic/diff.rs`).
- **Never ask another plugin on a world thread or in `run_async`.** Such a call may never come
  back, and all plugins share the server's background threads. Its values go through
  `src/lookup.rs`, whose own threads make no server call once the plugin stopped.
- **Watch the client's sidebar.** The server clears it by removing the objective, not by a
  display packet (`src/logic/sidebar.rs`).
- **Leave the server's scoreboard alone.** Boards are sent as packets, so teams, name colours and
  objectives of other plugins stay; do not switch to `scoreboard::Board` without keeping that.
- **No panics on input.** Check lengths and ranges of everything from players, commands, configs
  and files. A wrong element of a board is left out and reported.
- **Player values are text.** A placeholder value must not add markup.
- **Hidden players.** Counts and lists leave out the players hidden from the reader
  (`Player::hidden`).
- **Placeholders** are called from any thread: answer from memory, never block.
- **Least rights.** Permission nodes with safe defaults.
- **Compatibility.** SemVer for the plugin, a changelog entry per release; keep the SDK pinned to
  the oldest supported Soulshale release.
- **Keep the docs true.** README: commands, permissions, config keys, placeholders, supported
  Soulshale versions.

## Before a release

Run the checklist in
[Before publishing](https://github.com/hthoene/soulshale/blob/dev/docs/plugins-agents.md#10-before-publishing).
To list the plugin on [soulshale.org/plugins](https://soulshale.org/plugins): public GitHub
repository, topic `soulshale-plugin`, a short description.
