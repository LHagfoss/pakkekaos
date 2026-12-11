# Pakkekaos

A frantic multiplayer Christmas party game for the terminal. Grab presents, get
them to the sleigh, and knock them out of everyone else's hands.

> In development: the first release is not out yet.

## Install

```sh
curl -fsSL https://pakkekaos.lhagfoss.com/install | bash
```

macOS (Apple Silicon and Intel) and Linux (x86_64).

## Play

Run `pakkekaos` and pick from the menu:

- **Join game:** finds games on your Wi-Fi. Enter your name and the password.
- **Host game:** pick a password and put this window on the big screen.

To host and play on one computer, host in one terminal and join from another.

## Develop

```sh
cargo run
cargo clippy --all-targets -- -D warnings
cargo test
```
