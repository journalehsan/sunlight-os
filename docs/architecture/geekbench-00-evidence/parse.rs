use sunlight_elf::{classify_personality, DynamicImage};
fn main() {
    let b = std::fs::read(std::env::args().nth(1).unwrap()).unwrap();
    println!(
        "personality={:?} dynamic={:?} marker={}",
        classify_personality(&b),
        DynamicImage::parse(&b).map(|_| ()),
        &b[9..15] == b"HLNX01"
    );
}
