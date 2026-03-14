# nami

GPU-accelerated dual-pane file explorer for Windows, built with Rust and Iced.

## Features

- **Dual-pane layout** — side-by-side panes with resizable split
- **Frecency navigation** — zoxide-like jump to frequently visited directories (`Ctrl+J`)
- **Git integration** — branch name and file status (M/A/D/?) displayed inline
- **Auto-refresh** — file system changes detected automatically via notify
- **Session restore** — reopens last visited directories and window size on startup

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
| `F8` | Delete permanently |

### View
| Key | Action |
|-----|--------|
| `Ctrl+H` | Toggle hidden files |
| `Ctrl+S` | Cycle sort (Name → Size → Date → Ext) |
| `Ctrl+Shift+S` | Reverse sort direction |
| `/` | Filter files |

### Other
| Key | Action |
|-----|--------|
| `Ctrl+T` | Open terminal here |
| `Esc` | Close overlay / cancel |

## Installation

Requires Rust toolchain.

```sh
git clone <repo>
cd nami
cargo build --release
```

The binary will be at `target/release/nami.exe`.

## Tech Stack

| Component | Technology |
|-----------|-----------|
| Language | Rust 2021 |
| UI framework | [Iced](https://github.com/iced-rs/iced) 0.13 (wgpu / DirectX 12) |
| File watching | [notify](https://github.com/notify-rs/notify) 6 |
| Git | [git2](https://github.com/rust-lang/git2-rs) |
| Session / Jump DB | serde_json, stored in `%LOCALAPPDATA%\nami\` |

## Platform

Windows only (DirectX 12 backend).
