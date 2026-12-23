# Radiolet
A tiny internet radio for the Windows tray. One small exe, no installer, no runtime.

Türkçe: [README.tr.md](README.tr.md)

| Field | Value |
|---|---|
| Status | Prototype |
| Modules | software (Rust), research |
| Started | 2026-12-23 |

## Usage
- Left-click the tray icon: play or stop the last station.
- Right-click: stations, volume, search, edit list, quit.
- Search uses [radio-browser.info](https://www.radio-browser.info). Double-click a result to add and play it.
- Stations live in `%APPDATA%\radiolet\stations.txt`, one `Name | URL` per line.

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
