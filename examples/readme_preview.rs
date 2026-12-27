fn main() {
    let d = std::path::PathBuf::from(std::env::args().nth(1).unwrap_or(".".into()));
    let i = ghm::readme::detect(&d);
    print!("{}", ghm::readme::generate(&i, "Rilosupriyatno/rilshub"));
}
