//! Print the generated README: cargo run --example readme_preview [dir] [features.txt]
fn main() {
    let mut a = std::env::args().skip(1);
    let d = std::path::PathBuf::from(a.next().unwrap_or(".".into()));
    let mut i = ghm::readme::detect(&d);
    if let Some(f) = a.next() {
        i.features = std::fs::read_to_string(f).unwrap_or_default().lines().filter(|l| !l.trim().is_empty()).map(String::from).collect();
    }
    print!("{}", ghm::readme::generate(&i, "Rilosupriyatno/rilshub"));
}
