# Radiolet
A tiny internet radio for the Windows tray. One small exe, no installer, no runtime.

Türkçe: [README.tr.md](README.tr.md)

| Field | Value |
|---|---|
| Status | Prototype |
| Modules | software (Rust), research |
| Started | 2026-12-23 |

## Usage
- Left-click the tray icon: open the panel (stations, song, volume, search, quit).
- Right-click: play or stop the last station.
- Icon: grey is stopped, green is playing, blinking green and orange is connecting.
- Search uses [radio-browser.info](https://www.radio-browser.info). Double-click a result to add and play it.
- Stations live in `%APPDATA%\radiolet\stations.txt`, one `Name | URL` per line. The pencil button edits, reorders and deletes them.
- Every station keeps its own volume.
- The magnifier next to the song looks it up on the chosen service; click it again to try the next one. With Spotify, Apple Music or Qobuz it first asks Deezer's open catalogue whether the song exists, and opens YouTube if not.
- The gear button opens the settings: start with Windows, play on open, tray clicks, song pop-up, buffer, song search service, about. Click a row to change it. They are saved in `%APPDATA%\radiolet\settings.txt`.

## Folder structure
```
radiolet/
├─ software/     Windows app (Rust): src, tests
├─ research/     notes, experiments, measurements
└─ docs/         requirements, rules, devlog, decisions
```

## Quick start
Needs Rust (MSVC toolchain) on Windows. Run in `software/`:
- Build: `cargo build --release`
- Test: `cargo test` (add `-- --include-ignored` for the network tests)
- End-to-end test: `software/tests/e2e.ps1` (usage is at the top of the file)

## AI agent handoff
See `HANDOFF.md` for current state and next steps. Rules live in `AGENTS.md`.

## License
[MIT](LICENSE)
