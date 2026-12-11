# Pakkekaos

A frantic multiplayer Christmas party game for the terminal. Grab presents, get
them to the sleigh, and knock them out of everyone else's hands.

## Install

```sh
curl -fsSL https://pakkekaos.lhagfoss.com/install | bash
```

macOS (Apple Silicon and Intel) and Linux (x86_64).

## Play

Run `pakkekaos` and pick from the menu (the game is in Norwegian):

- **Bli med** (join): finds games on your Wi-Fi. Enter your name and the password.
- **Vær vert** (host): pick a password and put this window on the big screen.

To host and play on one computer, host in one terminal and join from another.

| Key | Does |
| --- | --- |
| WASD or arrows | Run |
| Space | Dash, or throw a snowball |
| 1, 2, 3 | Pick an upgrade between rounds |
| M | Mute |
| Esc twice | Leave |

On the big screen, Enter starts, B adds a bot, and the arrows change the settings.

Everyone needs the same version and the same network. Use Ghostty, iTerm2 or
kitty for the smoothest controls; Apple Terminal works too.

## Develop

```sh
cargo run
cargo clippy --all-targets -- -D warnings
cargo test
```
