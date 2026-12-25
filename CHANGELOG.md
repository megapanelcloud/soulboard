# Changelog

All notable changes to this project are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

## [0.1.1]

### Changed

- A player who just joined or whose board changed gets the values of other plugins before the
  updates of players who already see them, so lines that depend on slow values appear sooner.
- At most 64 threads fetch values of other plugins, at most four for one that hangs.
- A value of another plugin longer than 256 characters is cut.
- A board is only rebuilt when a rule, a frame or a value is due, and online players are counted
  once for all boards, so many players cost less.

### Fixed

- A placeholder reported as slow is reported again when it stops answering.
- `/sb reload` ends the threads of earlier values, so they no longer pile up, and asks a provider
  that hung again.
- The balance is not formatted when its answer comes back after the plugin stopped.
- Switching the board off brings back the sidebar another plugin showed before.

## [0.1.0]

**Needs Soulshale `0.1.0-beta.39` or newer.** The first version, a port of
[SimpleScore](https://github.com/RuiPereiraDev/SimpleScore).

### Added

- Animated sidebar scoreboards with a title and up to 15 lines, chosen per world, permission and
  condition.
- Lines that change with conditions, hidden score numbers, `&` codes, hex colours and MiniMessage.
- Built-in placeholders and those of other plugins; a line with a placeholder nothing knows is
  left out.
- `/sb toggle`, `/sb force`, `/sb info` and `/sb reload`; the on/off choice is kept.
- `%soulboard_scoreboard%` and `%soulboard_ishidden%`.
- Values of other plugins and the balance are fetched in the background, each on its own thread.
- English and German texts.
