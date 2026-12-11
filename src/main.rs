mod client;
mod game;
mod level;
mod online;
mod proto;
mod server;
mod ui;
mod update;

use clap::Parser;

/// A frantic multiplayer Christmas party game. Run it without options to play.
#[derive(Parser)]
#[command(version)]
struct Args {
    /// Get the newest version
    #[arg(long)]
    update: bool,
}

fn main() -> std::io::Result<()> {
    if Args::parse().update {
        return update::run();
    }
    ratatui::run(ui::run)
}
