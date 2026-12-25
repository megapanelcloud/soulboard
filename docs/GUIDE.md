# SoulBoard guide

How to change the boards. All files are in `plugins/soulboard/`; `/sb reload` reads them again.
If a file is not valid TOML, nothing changes and the message names the line. A single wrong
element is left out, reported in the log and counted in the answer of the command.

## boards.toml

Every table is a board. Its name (letters, digits, `-` and `_`; not `none`) is used in `config.toml`
and by `/sb force`.

```toml
[lobby]
hide-numbers = true
render-every = 20
lines = [
    "",
    "<#5ec8ff><b>Welcome",
    "<gray>Money <green>%money%",
    ["<yellow>/shop", "<gold>/shop"],
    { text = "<red>Staff online", conditions = ["staff"] },
    { first = [
        { text = "<red>Ping %player_ping% ms", conditions = ["highPing"] },
        "<gray>Ping %player_ping% ms",
    ] },
]

[lobby.title]
visible-for = 10
frames = [
    { text = "<gradient:#5ec8ff:#ffffff><b>MY SERVER", visible-for = 100 },
    "<white><b>MY SERVER",
]
```

### Board keys

| Key | Default | Meaning |
|---|---|---|
| `title` | none | The title; written like a line |
| `lines` | empty | The lines, top to bottom; a client shows at most 15 |
| `conditions` | none | The board is shown only when all of them hold |
| `hide-numbers` | `false` | No red numbers on the right |
| `visible-for` | `20` | Ticks an animation frame stays (20 ticks are one second) |
| `render-every` | `10` | Ticks until the value of a placeholder is read again, in texts, frames and scores |

### Lines

| Written as | Meaning |
|---|---|
| `"text"` | A fixed line; `""` is a blank one |
| `["a", "b"]` | An animation |
| `{ text = "a" }` or `{ frames = ["a", "b"] }` | The same with more keys |
| `{ first = [ .., .. ] }` | The first of these whose conditions hold; each is a text or a table |

Keys of a line table: `conditions`, `visible-for`, `render-every`, `score` (a number or a
placeholder; anything else is reported and the line left out) and `hide-number`. A table inside `first` takes `conditions`, `visible-for` and
`render-every`. A frame of an animation is a text or
`{ text = "..", visible-for = 40, render-every = 20 }`.

A line without `score` gets a number by its place, the top line the highest.

### Colours

MiniMessage (`<gray>`, `<#5ec8ff>`, `<b>`, `<gradient:red:gold>`, `<rainbow>`) and the older codes
(`&7`, `&l`, `&#5ec8ff`). Text that comes from a placeholder cannot add MiniMessage tags. Its
`&` and `§` codes work as in SimpleScore, so a value can colour the rest of its line, as
`%player_hearts%` does.

### Values of other plugins

Placeholders of other plugins and `%money%` are fetched in the background, on a thread for each
name, and the board shows the last answer. A changed value appears within two `render-every`
intervals. A board that appears or changes waits up to a second for new answers; meanwhile the
client keeps what it shows.

A plugin that is slow delays its own value only: it is asked for one player after the other,
players who just joined or whose board changed first. One that does not answer keeps its lines at
the last value, and leaves them out of a board that appears later. The server log names such a
placeholder once after a call of 50 ms or more, and once after a second without an answer.

A value of more than 256 characters, colour codes included, is cut and ends with `…`; a code at
the cut is left out whole.

`/sb reload` starts the fetching over. There are at most 64 fetching threads, one for each
different value and counting those of calls that have not come back; a value beyond that stays
empty until a thread ends. One hanging value keeps at most four, however often you reload.

### Lines that are left out

A line with a placeholder that nothing knows is not shown, and the blank lines around it close up.
So the money line appears only with an economy plugin. In a title only the placeholder itself is
dropped. The log names each unknown placeholder once.

## conditions.toml

Every table is a condition. Boards and lines name them in `conditions`; `!name` turns one round.
All named conditions have to hold. A name that no condition has never holds.

```toml
[staff]
type = "permission"
permission = "myserver.staff"

[lowHealth]
type = "less-than"
input = "%player_health%"
value = 8

[creative]
type = "equals"
input = "%player_gamemode%"
value = "creative"
ignore-case = true
```

| Type | Keys | Holds when |
|---|---|---|
| `permission` | `permission`, `parse-permission` | The player has the permission |
| `greater-than`, `less-than` | `input`, `value`, `or-equal` | Both are numbers and compare so |
| `equals`, `contains`, `starts-with`, `ends-with` | `input`, `value`, `ignore-case` | The texts compare so |

Placeholders are replaced in `input` unless `parse-input = false`, in `value` only with
`parse-value = true` and in `permission` only with `parse-permission = true`.

## config.toml

| Key | Default | Meaning |
|---|---|---|
| `config-version` | `1` | Format of the file |
| `update-ticks` | `2` | Ticks between two updates of the boards, `1` to `100` |
| `check-ticks` | `10` | Ticks between two checks of permissions and conditions, `1` to `1200` |
| `[[worlds]]` `match` | | A dimension key such as `minecraft:the_nether`; `*` stands for any text |
| `[[worlds]]` `boards` | | Of these the player sees the first whose conditions hold |
| `style.prefix` | `"SoulBoard"` | Name before chat messages; `""` for none |
| `style.accent`, `style.text`, `style.value`, `style.error` | `"#5ec8ff"`, `"gray"`, `"white"`, `"red"` | Colours of the chat messages: a colour name or `#rrggbb` |

The first `[[worlds]]` entry that matches counts. A world without a matching entry has no board.
Unknown keys and colour names are reported.

## Data

`data.json` keeps who switched their board off. Forced boards last until the player leaves.

## How the board is sent

SoulBoard sends the sidebar straight to each client and leaves the server's scoreboard as it is. So
teams, name colours and objectives that commands or other plugins set up stay. An update carries
only the title or lines that changed.

The board comes back one update after another sidebar is cleared or removed; a sidebar that is
swapped for another one stays. Without a board (switched off,
or none for the world) the sidebar the board covered is shown again: another plugin's, as long as
the client still has it, or else the one of the server's scoreboard.
