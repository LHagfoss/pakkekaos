# Browser game

From this directory, build with `sh build.sh`, run `node --test test.mjs`,
then use `wrangler dev`. Build again before `wrangler deploy`. Use a Rust
toolchain with the wasm32-unknown-unknown target. The script also handles
Homebrew Rust with its bundled std sources and rustup's linker.

Each game runs the Rust simulation in a Cloudflare Durable Object. A second
object per network lists short-lived codes. The browser uses the same Wasm
module to decode postcard snapshots and load level geometry. The terminal
install page lives at /terminal and the original installer redirects remain.
The QR encoder in public/qr.js is the browser bundle of the QRCode vendor
directory from qrcode-terminal. See public/qr-license.txt.
