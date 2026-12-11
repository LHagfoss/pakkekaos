mod client;
mod game;
mod proto;
mod server;
mod ui;

fn main() -> std::io::Result<()> {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("pakkekaos {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    ratatui::run(ui::run)
}
