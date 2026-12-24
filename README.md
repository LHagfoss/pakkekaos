# Pakkekaos

A multiplayer Christmas party game for the browser and terminal. Grab presents, get
them to the sleigh, and knock them out of everyone else's hands.

## Play in a browser

Open [Pakkekaos](https://pakkekaos.lhagfoss.com). Choose **Lag et spill** to
host and play, or **Vis på storskjerm** to host on a shared screen. Up to 12
players can join. Drag on the left to run and tap **Stup** on the right to dash.
Walk over presents to collect them, then run to the red sleigh to score.

![Pakkekaos on a phone with the joystick and dash button](website/phone.png)

The game needs internet access. Anyone sharing the host's public IPv4 address
or IPv6 /64 can see the room code. Anyone with the code or QR link can join.
Use the code when network discovery misses a room. Browser and terminal rooms
are separate. A browser round runs in memory and can be lost on server restart.

## Install for the terminal

macOS or Linux:

```sh
curl -fsSL https://pakkekaos.lhagfoss.com/install | bash
```

Windows, in PowerShell:

```powershell
irm https://pakkekaos.lhagfoss.com/install.ps1 | iex
```

If Windows asks about the network when you host, allow it, or nobody can join.

## Play in the terminal

Run `pakkekaos` and pick from the menu (the game is in Norwegian):

- **Bli med** (join): finds games on your Wi-Fi. Enter your name and the password.
- **Vær vert** (host): pick a password and put this window on the big screen.

Friends elsewhere can join too: the host presses N and sends them the code, which
they enter under **Bli med**. Only the host needs
[cloudflared](https://developers.cloudflare.com/tunnel/downloads/)
(`brew install cloudflared`).

To host and play on one computer, host in one terminal and join from another.

| Key | Does |
| --- | --- |
| WASD or arrows | Run |
| Space | Dash, or throw a snowball. Dash into frozen friends to free them |
| 1, 2, 3 | Pick an upgrade between rounds |
| M | Mute |
| Esc, then Enter | Leave |

**Vis reglene** in the menu, or R on the big screen, acts out the rules.

On the big screen, Enter starts, B adds a bot, and the arrows change the settings.
Set **Kaos** to FULLT for events that pile up on each other.

Everyone needs the same version (`pakkekaos --update`) and, without a code, the same network.
Use Ghostty, iTerm2 or kitty on a Mac, kitty or foot on Linux, and Windows
Terminal on Windows for the smoothest controls; Apple Terminal works too.

## Develop

```sh
cargo run
cargo clippy --all-targets -- -D warnings
cargo test
```
