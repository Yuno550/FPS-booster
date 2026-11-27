# Community game guides

Each file here is the in-game settings for one game, written by the community.
FrameForge shows them on the Graphics mode screen, under "Game guides". They are
advice only: the app never changes a game's own settings files.

## Add a guide

1. Copy `_example.json` and name the copy after the game, in lower case with
   dashes, like `counter-strike-2.json`. Files starting with `_` are skipped.
2. Fill it in:

| Field | What goes there |
|---|---|
| `game` | The game's name, as players know it. |
| `exe` | The game's program name, like `cs2.exe`. Task Manager shows it. |
| `author` | Your GitHub name. |
| `updated` | The date you checked these settings, `YYYY-MM-DD`. Games change their menus, so this matters. |
| `sources` | One or more `https://` links that back the advice: the game's own notes, a benchmark, a GPU maker's guide. Required. |
| `settings` | 1 to 30 items. Each has `setting` (the name in the game's menu), `value` (what to pick) and `why` (one sentence). |

3. Run `npm run build` in `app/`. It checks every guide and stops with a clear
   message if something is off.
4. Open a pull request. Say which PC you tested on.

## Rules

- Advice must be backed by a source, not "trust me".
- No settings that cheat, break a game's terms, or need modding files.
- Keep `why` to one plain sentence a new player understands.
- Text only. No links in `setting`, `value` or `why`.
