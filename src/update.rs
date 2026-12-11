//! Updates the game by running its installer again.

use std::{
    env,
    io::{Error, Result},
    process::{Command, exit},
};

pub fn run() -> Result<()> {
    // The same commands the website tells people to paste.
    const SCRIPTS: &str = "https://raw.githubusercontent.com/LHagfoss/pakkekaos/main/scripts";
    let mut command = if cfg!(windows) {
        let mut c = Command::new("powershell");
        c.args(["-NoProfile", "-Command"]).arg(format!("irm {SCRIPTS}/install.ps1 | iex"));
        c
    } else {
        let mut c = Command::new("bash");
        c.args(["-o", "pipefail", "-c"]).arg(format!("curl -fsSL {SCRIPTS}/install.sh | bash"));
        c
    };
    let exe = env::current_exe()?.canonicalize()?;
    let dir = exe.parent().ok_or_else(|| Error::other("no install folder"))?;
    // PowerShell trips over the long form of a Windows path.
    let dir = dir.to_string_lossy();
    let status = command
        .env("PAKKEKAOS_BIN_DIR", dir.trim_start_matches(r"\\?\"))
        .env("PAKKEKAOS_HAVE", env!("CARGO_PKG_VERSION"))
        .status()?;
    // The installer has already said what went wrong.
    exit(status.code().unwrap_or(1))
}
