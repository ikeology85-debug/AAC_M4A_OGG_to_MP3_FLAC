# AAC_M4A_OGG to MP3_FLAC — application manual

**English** | [Русский](README.ru.md) | [Changelog](CHANGELOG.md)

Audio converter right inside Windows Explorer: **CTRL + LEFT CLICK** on a
`.m4a` / `.ogg` / `.aac` file → popup menu → pick a format → the converted file
appears in the same folder. The original is never deleted or modified.

**Especially useful for:** REAPER (and other DAW/editing software) users —
when these files are not readable or import fails, convert them to MP3/FLAC in
a single click without opening any third-party converter.

---

## 1. What you need

| Component | Purpose | Where to get it |
|---|---|---|
| Windows 10/11 (x64) | target OS | — |
| `ffmpeg.exe` | conversion engine | https://www.gyan.dev/ffmpeg/builds/ — put it next to `AAC_M4A_OGG_to_MP3_FLAC.exe` or in PATH |
| `AAC_M4A_OGG_to_MP3_FLAC.exe` | the application itself | build from source (see §4) or use the installer |

No other software is required: the app is portable, it only touches the
registry for autostart, and no internet connection is needed.

## 2. How to use it

1. Run `AAC_M4A_OGG_to_MP3_FLAC.exe` (double click). No window appears — the
   program runs in the background; its icon lives in the system tray (possibly
   under "hidden icons" — the `^` button near the clock).
2. In Explorer, hold **CTRL** and left-click a `.m4a`, `.ogg` or `.aac` file.
3. A golden circle appears at the cursor:
   - **left half** — convert to **FLAC**;
   - **right half** — convert to **MP3**.
4. Conversion runs (ffmpeg writes the file next to the original, keeping the
   same base name: `song.m4a` → `song.mp3` / `song.flac`; an existing file
   with the same name is overwritten). The original stays untouched.
5. Click away from the circle to cancel (the popup closes without converting).

### Quitting the application
- Click the tray icon → **"Exit"** (standard Windows menu), or
- hotkey **Ctrl + Alt + Q** (works at any time).

### Autostart
On first run the app registers itself in autostart by itself
(`HKCU\...\Run`, value `AAC_M4A_OGG_to_MP3_FLAC`). To remove it:

```bat
reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v AAC_M4A_OGG_to_MP3_FLAC /f
```

Running the exe again is guarded by a mutex: a second copy exits silently.

## 3. How it works (architecture)

The app is written in **Rust** (edition 2021) with no external crate
dependencies and without the `windows` crate — the entire Win32 API is
declared directly via `extern "system"` FFI declarations (kernel32, user32,
gdi32, shell32, ole32, userenv). One file, `src/main.rs`; GUI app
(`#![windows_subsystem = "windows"]` — no console window).

Mechanisms used:

- **Global hooks** (`SetWindowsHookExW`, WH_KEYBOARD_LL + WH_MOUSE_LL):
  catch CTRL+click in Explorer without touching foreign processes.
- **UIA (UI Automation)** via COM interfaces called manually through vtables
  (`IUIAutomation`, `ControlViewWalker`, `TreeWalker`): determines that the
  click landed exactly on the audio file's name in the Explorer list and reads
  its path. Walks up to 6 levels up the tree — on Explorer 26H2 the name cell
  is not a standalone list. On 26H2 the rows come back **without extensions**,
  so the row name is resolved to an actual file on disk: the folder is cached
  per Explorer window and, if needed, a single fast directory scan runs — no
  PowerShell per click.
- **Conversion popup**: a single layered window (WS_EX_POPUP) with translucency
  (alpha 220) and a color key; the circle is drawn by rasterizing ellipse chords
  line by line (region `CombineRgn` returns NULL on this OS — a workaround),
  double-buffered WM_PAINT against flicker.
- **Tray icon**: `Shell_NotifyIconW(NIM_ADD)`, a 1×1 px host window off-screen
  (it must be visible — otherwise the shell won't give it focus; WS_EX_TOOLWINDOW
  keeps it hidden everywhere). Click → deferred handling via `PostMessageW` (a
  direct TrackPopupMenu call during the click gets cancelled by the shell) →
  standard `CreatePopupMenu`/`TrackPopupMenu` menu without TPM_RETURNCMD; the
  command arrives as WM_COMMAND. The tray window is activated before the menu:
  AttachThreadInput + SetForegroundWindow + an 80 ms pause.
- **Hot exit**: `RegisterHotKey` (Ctrl+Alt+Q) → WM_HOTKEY → proper cleanup
  (icon removal, unhooking).
- **Conversion**: `std::process::Command` launches ffmpeg
  (`-vn -acodec flac` or `-vn -b:a 320k mp3`); ffmpeg is looked up at a fixed
  dev path first (`find_ffmpeg` in `src/main.rs`), then in PATH — on other
  machines just put `ffmpeg.exe` in PATH.
- **Single instance**: named mutex `AAC_M4A_OGG_to_MP3_FLAC_SingleInstance`.
- **Log**: `AAC_M4A_OGG_to_MP3_FLAC.log` written next to the executable —
  every event (clicks, menus, conversions) is written there for debugging.

## 4. Building from source

```powershell
cargo +stable-x86_64-pc-windows-gnu build --release
```

Resulting file: `target\release\AAC_M4A_OGG_to_MP3_FLAC.exe`. Stop the running
service before rebuilding (the exe is locked). The MSVC toolchain is not used.

## 5. Installation

Ready installer: `installer\output\AAC_M4A_OGG_to_MP3_FLAC-Setup-0.2.0.exe`
(built from `installer\setup.iss` with
`"C:\Users\<you>\AppData\Local\Programs\Inno Setup 6\ISCC.exe" installer\setup.iss`;
requires [Inno Setup 6](https://jrsoftware.org/isinfo.php)).

The installer (no admin rights needed):
- copies the exe to `%LOCALAPPDATA%\Programs\AAC_M4A_OGG_to_MP3_FLAC`;
- creates a Start Menu shortcut (and optionally a desktop icon);
- offers to launch the app right away;
- checks for ffmpeg and warns if it is missing;
- removes the autostart registry value on uninstall.

To uninstall: "Settings → Apps → AAC_M4A_OGG_to_MP3_FLAC" or `unins000.exe`
from the installation folder.

## 6. Known limitations

- On Windows 11 26H2 (build 26300, Insider) the icon may appear only under
  "hidden icons" instead of the main tray — that is OS behavior.
- Conversion can be cancelled only by clicking away from the popup; the
  minimalist design has no separate "Cancel" button (by user's decision).
- Output formats: FLAC (lossless) and MP3 at 320 kbps.