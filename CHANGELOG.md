# Changelog

All notable changes to this project are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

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
