# Changelog

**English** | [Русский](CHANGELOG.ru.md)

All notable changes to this project are documented here.
The format follows [Keep a Changelog](https://keepachangelog.com/); versions follow semantic versioning.

## [0.2.0] — 2026-12-13

A maintenance release: fixes CTRL+click conversion on Windows 11 26H2 and
eliminates system-wide mouse lag.

### Fixed

- **CTRL+click conversion on Windows 11 26H2**: Explorer's UIA tree now returns
  list row names **without extensions** (and Explorer hides extensions by
  default), so exact name matching no longer matched the file. Row names are
  resolved to real files on disk: the folder is cached per Explorer window and,
  if needed, scanned with a single fast directory pass — no PowerShell or
  external processes on click.
- **Selection fallback**: compared the full file name (with extension) against
  the row's base name, so it never matched; now compares file stems,
  case-insensitively.
- **Folder scan paths**: candidate paths were built relative to the process
  working directory instead of the target folder; now joined with the folder.
- **System-wide mouse lag / freezing**: the low-level hook thread was blocked
  by a Sleep-retry loop while waiting for the UIA tree to settle. Retries are
  now shallow and non-blocking — the hook never sleeps and never spawns
  processes.

### Removed

- All diagnostic scaffolding from the UIA investigation era: `probe_grid`,
  `probe_scan`, `smoke_test`, `ua_probe`, `ui_demo`, `describe_point`,
  `audio_class`, `attach_parent_console`, `grid_enum_cb`,
  `foreground_process_is_explorer`, and the CLI modes that invoked them
  (`--smoke`, `--ua-probe`, `--probe-grid`, `--scan`, `--ui-demo`). `main()`
  now only starts the tray service. `src/main.rs` is leaner again and the
  build is warning-free.

### Docs

- Added this changelog (plus `CHANGELOG.ru.md`).
- README: the log is written next to the executable (not in `target\release`);
  UIA row-name resolution described; installer version bumped to 0.2.0.

## [0.1.0] — 2026-12-08

- First release: Windows tray service; CTRL+click on `.m4a`/`.ogg`/`.aac` in
  Explorer opens a popup to convert to FLAC or MP3 via ffmpeg; autostart;
  single-instance mutex; Ctrl+Alt+Q hot exit; Inno Setup installer.