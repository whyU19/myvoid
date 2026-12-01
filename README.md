## Install

Boot the Void live ISO (glibc), then:

```bash
git clone https://github.com/whyU19/myvoid && cd myvoid && sudo bash setup
```

`setup` asks for a mode:
1. **Full install**: wipes the whole disk and installs Void.
2. **Post install**: only installs packages, dotfiles, Rust tools and dwl.

Wayland only: **dwl** + **foot**. Log in on tty1 and dwl starts.

## Key bindings (Super)

| Key | Action |
|-----|--------|
| Shift+Enter / a | Terminal / launcher |
| Shift+q / Shift+l | Quit dwl / lock screen |
| j k / h l | Focus window / resize master |
| Shift+c | Kill window |
| t f m / Space | Layout: tile, floating, monocle / cycle |
| Shift+Space | Toggle floating |
| Shift+f or e | Fullscreen |
| 1-9 / Shift+1-9 / Tab | Switch tag / move window / previous tag |
| - = / Shift+- = / Shift+m | Brightness / volume / mute |
| x | Resolution and refresh rate |
| v | Clipboard history |
| n | Notification history |
| p | Password Picker |
| w / Shift+b | Wi-Fi / Bluetooth |
| s / Shift+s | Screenshot full / area |
| r / Shift+r | Record screen / area (again to stop) |
| [ / ] | Previous / next background |

## Theme

The terminal is the single source of truth: the shell, dwl, Neovim,
qutebrowser, the launcher and the other UI tools read
`~/.config/foot/foot.ini` at startup. Neutral colors are derived from
`background`/`foreground`; accents come from `regular1`-`regular6`. The
`[main] font=` line supplies the family, size, weight and slant for the
launcher, status bar, qutebrowser and its local home page. Change the palette
or font there, then restart the app (or log out/in for dwl).

## Rust tools

Sources in `~/.config/tools`, binaries in `~/.local/bin/`.

| Tool | What it does |
|------|--------------|
| `menu` | launcher; `menu -r` is the launcher and calculator |
| `status` | Top bar and notification daemon |
| `setbg` | Background: `next`, `prev`, `restore`, or an image |
| `view` | Image viewer |
| `play` | Audio and video player (ffmpeg) |
| `display` | Resolution and refresh rate menu; `restore` |
| `lock` | Screen locker; `lock -a 300 600` locks after 300 s, screens off after 600 s |
| `capture` | `shot [area]`, `rec [area]` |
| `clipboard` | Copy, `paste`, `history`, `watch`; `--secret --once` for private one-shot copies |
| `notif` | Notification history: `notif history`; kept without a count limit |
| `pass` | KeePass password picker for the launcher; copies through `clipboard` |

`pass` has no TUI or config file: open the launcher (`Super+a`), choose
**Pass**, then pick an entry; the password goes to the clipboard and is cleared
after `CLIPBOARD_TIMEOUT` seconds. `pass --field user`, `pass --field totp` and
`pass --field url` copy the other fields, and `pass init` creates a vault. The
vault path, optional keyfile and timeout are constants in
`tools/pass/src/main.rs`; edit them and rebuild.

`clipboard` keeps the history without a count limit: text is never removed, only the oldest images are deleted once `~/.cache/clipboard` grows past 1 GB. Set `CLIPBOARD_MAX_MB` to change that (`0` disables pruning).

Rebuild: `cd ~/.config/tools && cargo build --release`, then copy `target/release/<name>` to `~/.local/bin/<name>`.