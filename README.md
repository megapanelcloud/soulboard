# SoulBoard

<img src="docs/images/icon.png" alt="MegaPanel logo" width="96" align="right">

[![License: MIT](https://img.shields.io/badge/license-MIT-blue)](LICENSE)

Animated scoreboards at the side of the screen for [Soulshale](https://soulshale.org) servers: show
money, players online and more, with other boards per world, permission or condition.

SoulBoard is a native Soulshale plugin written in Rust. It is a port of
**[SimpleScore](https://github.com/RuiPereiraDev/SimpleScore)** by Rui Pereira, licensed like the
original under the MIT License. It is not the original and is not affiliated with its author; see
[Credits](#credits).

![A player's view with the default scoreboard: name, money, kills, deaths, world, players online and ping](docs/images/scoreboard.png)

*The scoreboard right after installing, with money from an economy plugin.*

> [!TIP]
> **Need a Minecraft server?** Host your Soulshale server at [MegaPanel](https://megapanel.cloud/): free Soulshale package, plugins, console and backups in one panel.

| Animated title | Another board in the Nether |
|---|---|
| <img src="docs/images/animation.gif" alt="A light running through the title WELCOME" width="250"> | <img src="docs/images/nether.png" alt="The Nether board with health, level, money and a low health warning" width="620"> |

**Needs Soulshale `0.1.0-beta.39` or newer** (Minecraft 26.4.1, plugin API 1.0). Players need a
Minecraft client of version 1.20.3 or newer; older ones see no board.

## Features

- Title and up to 15 lines, each of them fixed or animated, with `&` codes, `&#rrggbb` and
  MiniMessage including gradients.
- Several boards: per world, per permission and by conditions such as low health. A line can change
  with conditions too.
- No red numbers, or your own scores per line.
- No flicker: a board is only sent where it changed.
- Built-in placeholders for player and server, money from the server's economy plugin, and the
  placeholders of other plugins. A line whose placeholder nothing knows is left out, so nothing
  shows raw.
- Each player can switch their board off; the choice is kept across restarts.
- `/sb reload` applies changed files without a restart and keeps the old boards if a file has an
  error.
- Keeps what other plugins do with the scoreboard: teams, name colours, numbers below names and in
  the tab list stay as they are.
- Players hidden from the viewer are not counted. A new player is counted half a second after
  joining, so that a vanish plugin can hide them first.
- Values of other plugins and the balance are fetched on threads of SoulBoard's own, one for each
  value. A slow or stuck plugin holds up only its own value: not the server, not the background
  tasks of other plugins and not the other values.
- English and German texts, translatable with `lang/<locale>.json`.

## Installation

1. Download `soulboard-0.1.1.soul` from the
   [releases page](https://github.com/megapanelcloud/soulboard/releases) and put it into the
   `plugins/` folder of the server. The released file is built for Linux on x86-64; for other
   platforms see [Building](#building).
2. Start the server. Everyone now sees the default board; `plugins/soulboard/` gets the files to
   change it.

For money on the board, install an economy plugin such as
[SoulBasics](https://github.com/megapanelcloud/soulbasics).

## Commands

`/soulboard` or `/sb`:

| Command | What it does |
|---|---|
| `/sb`, `/sb help` | Shows the commands |
| `/sb toggle [on\|off]` | Switches your board on or off |
| `/sb toggle <player> [on\|off]` | The same for another player |
| `/sb force <board\|none> [player]` | Shows a certain board until the player leaves, if its conditions hold; `none` goes back |
| `/sb info [player]` | Tells which board is shown |
| `/sb reload` | Reads `config.toml`, `boards.toml` and `conditions.toml` again |

The console can use the commands that name a player, and `reload`.

![The command help and the answer of /sb info in the chat](docs/images/commands.png)

*`/sb help` and `/sb info`.*

## Permissions

| Node | Default | Allows |
|---|---|---|
| `soulboard.command.help` | everyone | `/sb` and `/sb help` |
| `soulboard.command.toggle` | everyone | `/sb toggle` for yourself |
| `soulboard.command.toggle.other` | operators | `/sb toggle` for others |
| `soulboard.command.force` | operators | `/sb force` for yourself |
| `soulboard.command.force.other` | operators | `/sb force` for others |
| `soulboard.command.info` | operators | `/sb info` for yourself |
| `soulboard.command.info.other` | operators | `/sb info` for others |
| `soulboard.command.reload` | operators | `/sb reload` |

For permissions for players who are not operators use a permission plugin such as soulshale-perms.

## Configuration

Three files in `plugins/soulboard/`, explained in [docs/GUIDE.md](docs/GUIDE.md):

- `boards.toml`: the boards with their titles and lines.
- `conditions.toml`: named conditions that boards and lines can ask for.
- `config.toml`: which world shows which board, the speed and the chat colours.

A small board:

```toml
[lobby]
hide-numbers = true
title = ["<gold><b>MY SERVER", "<yellow><b>MY SERVER"]
lines = [
    "",
    "<gray>Money <green>%money%",
    "<gray>Online <white>%server_online%",
    "",
]
```

Put `boards = ["lobby"]` into a world's entry in `config.toml` and run `/sb reload`.

## Placeholders

### On the board

| Placeholder | Value | Example |
|---|---|---|
| `%player_name%`, `%player_displayname%` | Name of the player | `Alex` |
| `%player_uuid%` | UUID of the player | `069a79f4-44e9-4726-a5be-fca90e38aaf5` |
| `%player_health%`, `%player_maxhealth%` | Health and its maximum, in half hearts | `17`, `20` |
| `%player_hearts%` | Health as ten hearts | `❤❤❤❤❤❤❤❤❤❤` |
| `%player_level%` | Experience level | `12` |
| `%player_gamemode%` | Game mode | `Survival` |
| `%player_ping%` | Ping in milliseconds | `31` |
| `%player_kills%`, `%player_deaths%` | Players killed and deaths | `3`, `1` |
| `%player_world%` | Dimension of the player | `minecraft:the_nether` |
| `%world%` | The same, readable | `Nether` |
| `%player_world_online%` | Players in the same world | `4` |
| `%server_online%`, `%server_maxplayers%` | Players online and the limit | `7`, `20` |
| `%money%` | Balance from the economy plugin | `$12,480` |

Any other placeholder is asked for at the server, so those of
[soulshale-placeholders](https://github.com/MobilGame06/soulshale-placeholders) and of other plugins
work, for example `%server_tps%` or `%soulskins_skin%`. SoulBoard also runs without them. Such a
plugin decides itself whether its values count hidden players.

A value of more than 256 characters is cut and ends with `…`.

These values and `%money%` are fetched in the background and the board shows the last answer, so
a change appears within two `render-every` intervals. A plugin that is slow to answer is asked for
one player after the other, so its value updates more rarely the more players are online. A player
who just joined or whose board changed goes ahead of these updates. Lines can still be missing for
a while when many boards appear at once, for example after switching SoulBoard on with a full
server: 100 players and 60 ms for each answer are about 6 seconds.

A value that takes 50 ms or longer is named once in the server log, and once more if it does not
answer for a second. `/sb reload` starts the fetching over, so a plugin that hung is asked again.
There are at most 64 fetching threads, one for each different value the boards use and one for
each call that has not come back. A value beyond that stays empty until a thread ends, so keep
below 64 different placeholders of other plugins. A value whose provider hangs keeps at most four
threads, however often you reload.

### Offered to other plugins

| Placeholder | Value | Example |
|---|---|---|
| `%soulboard_scoreboard%` | Name of the board the player sees, else `none` | `default` |
| `%soulboard_ishidden%` | Whether the player switched the board off | `false` |

## Differences to SimpleScore

- Files are TOML instead of YAML, and lines are written top to bottom; you need no score numbers.
  A SimpleScore configuration cannot be copied over.
- Worlds are matched by dimension key with `*` for any part, not by regular expression.
- WorldGuard regions cannot choose a board: Soulshale has no public region API for plugins yet.
- `/sb toggle` for yourself is allowed to everyone.
- `/sb force` takes `<board> [player]`, not `<player> <board>`.
- The permissions are named `soulboard.command.*`, not `simplescore.cmd.*`.
- There is no programming interface for other plugins to set boards or hide them.
- A board or line that names a condition which does not exist is never shown, instead of being
  shown to everyone.
- A line with an unknown placeholder is left out.
- No update check and no usage statistics. `/sb version` is missing; the server's plugin list shows
  the version.
- Permissions are checked again every half second instead of on changes of a permission plugin.
- Only clients of version 1.20.3 or newer get a board.

## Good to know

- The sidebar holds one thing at a time. A board takes it when it appears, also from a sidebar
  set with `/scoreboard objectives setdisplay sidebar` or by another plugin before.
- A sidebar set while the board is shown stays, also when it is swapped for another one; when it
  is cleared or removed, the board returns a moment later.
- Switching the board off brings back the sidebar it covered: another plugin's, as long as the
  client still has it, or else the one of the server's scoreboard.
- Bedrock players have not been tried.

## Building

With Rust from `rust-toolchain.toml`:

```sh
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
scripts/package.sh
```

The script builds the plugin for your own platform and writes `dist/soulboard-<version>.soul` and
`dist/SHA256SUMS`. The package runs on that platform only. With
[cargo-zigbuild](https://github.com/rust-cross/cargo-zigbuild) installed, a Linux package needs glibc
2.28, as the server does; without it, a glibc at least as new as that of the building machine.

## Credits

SoulBoard is based on [SimpleScore](https://github.com/RuiPereiraDev/SimpleScore), Copyright (c)
2018-2026 Rui Pereira, MIT License. The plugin was written anew in Rust for Soulshale in 2026. It
follows the original in how boards, lines, frames and conditions work, and in the names of commands
and permissions.

Please report problems with SoulBoard here, not to the SimpleScore project.

## License

SoulBoard is free software under the [MIT License](LICENSE). The licences of the libraries compiled
into it are in [THIRD_PARTY_LICENSES](THIRD_PARTY_LICENSES); the `.soul` package also carries the
notices of the Rust standard library. The MegaPanel name and logo are not covered by the MIT license.

---
Made by [MegaPanel](https://megapanel.cloud/) · Host your Soulshale server now at [megapanel.cloud](https://megapanel.cloud/)

Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.
