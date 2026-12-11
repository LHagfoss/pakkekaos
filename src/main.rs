fn main() {
    if std::env::args().nth(1).as_deref() == Some("--version") {
        println!("pakkekaos {}", env!("CARGO_PKG_VERSION"));
    } else {
        println!("Pakkekaos is being wrapped. Come back soon!");
    }
}
