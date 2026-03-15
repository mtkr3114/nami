# nami

GPU-accelerated dual-pane file explorer for Windows, built with Rust and Iced.

## Features

- **Dual-pane layout** — side-by-side panes with resizable split
- **Frecency navigation** — zoxide-like jump to frequently visited directories (`Ctrl+J`)
- **Recent directories** — quick access to recently visited directories (`Ctrl+E`)
- **Bookmarks** — pin favorite directories to the sidebar (`Ctrl+B`)
- **Git integration** — branch name and file status (M/A/D/?) displayed inline
- **Auto-refresh** — file system changes detected automatically via notify
- **Session restore** — reopens last visited directories and window size on startup
- **File icons** — symbol icons per file type (code, image, audio, video, archive, etc.)
- **Text preview** — preview text files without leaving the explorer (`P`)
- **Zip support** — compress and extract zip archives via context menu
- **Progress bar** — visual feedback for copy/move operations
- **High DPI** — PerMonitorV2 DPI awareness for crisp rendering on all displays
- **Crash log** — panics are written to `%LOCALAPPDATA%\nami\nami.log`

## Keyboard Shortcuts

### Navigation
| Key | Action |
|-----|--------|
| `↑` / `↓` | Move cursor |
| `Enter` | Enter directory / open file |
| `Backspace` | Go to parent directory |
| `Tab` | Switch active pane |
| `Alt+←` / `Alt+→` | Back / Forward history |
| `Ctrl+J` | Jump bar (frecency search) |
| `Ctrl+E` | Recent directories |
| `Ctrl+L` | Direct path input |
| `Ctrl+D` | Drive selector |
| `Ctrl+R` | Manual refresh |

### Selection
| Key | Action |
|-----|--------|
| `Space` | Toggle selection |
| `Shift+↑` / `Shift+↓` | Range select |
| `Ctrl+A` | Select all |

### Clipboard
| Key | Action |
|-----|--------|
| `Ctrl+C` | Copy selected |
| `Ctrl+X` | Cut selected |
| `Ctrl+V` | Paste to active pane |
| `Ctrl+Shift+C` | Copy path as text |

### File Operations
| Key | Action |
|-----|--------|
| `F2` | Rename |
| `F5` | Copy to other pane |
| `F6` | Move to other pane |
| `F7` | New folder |
| `Shift+F7` | New file |
| `Delete` | Move to Recycle Bin |
| `F8` | Delete permanently (with confirmation) |
| `Right-click` | Context menu (open, rename, copy, cut, paste, zip, delete, properties) |

### View & Preview
| Key | Action |
|-----|--------|
| `P` | Preview text file |
| `Ctrl+H` | Toggle hidden files |
| `Ctrl+S` | Cycle sort (Name → Size → Date → Ext) |
| `Ctrl+Shift+S` | Reverse sort direction |
| `/` | Filter files |

### Bookmarks & Other
| Key | Action |
|-----|--------|
| `Ctrl+B` | Toggle bookmark for current directory |
| `Ctrl+T` | Open terminal here (Windows Terminal / PowerShell) |
| `Esc` | Close overlay / cancel |

## Data Storage

| Data | Path |
|------|------|
| Session (dirs, window size) | `%LOCALAPPDATA%\nami\session.json` |
| Jump DB (frecency) | `%LOCALAPPDATA%\nami\jump.json` |
| Bookmarks | `%LOCALAPPDATA%\nami\bookmarks.json` |
| Crash log | `%LOCALAPPDATA%\nami\nami.log` |

## Installation

### From release zip

Download `nami-vX.X.X.zip`, extract and run `nami.exe`.

### Build from source

Requires Rust toolchain.

```sh
git clone <repo>
cd nami
cargo build --release
```

The binary will be at `target/release/nami.exe`.

To build a distribution package:

```powershell
.\dist.ps1
```

## Tech Stack

| Component | Technology |
|-----------|-----------|
| Language | Rust 2021 |
| UI framework | [Iced](https://github.com/iced-rs/iced) 0.13 (wgpu / DirectX 12) |
| File watching | [notify](https://github.com/notify-rs/notify) 6 |
| Git | [git2](https://github.com/rust-lang/git2-rs) |
| Trash | [trash](https://github.com/Byron/trash-rs) 3 |
| Session / Jump DB | serde_json, stored in `%LOCALAPPDATA%\nami\` |

## Platform

Windows only (DirectX 12 backend, PerMonitorV2 DPI awareness).
