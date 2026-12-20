//! Prints the payload capacity of every version at every error-correction level
//! as a Markdown table. Run with `cargo run --example capacity_table`.

use idh_smc::{EccLevel, Encoder, Version};

fn main() {
    println!("| Version | Modules | Low | Medium | Quartile | High |");
    println!("|---|---|---|---|---|---|");
    for v in 1..=80u8 {
        let ver = Version::new(v).unwrap();
        let cap = |e| Encoder::capacity(e, ver);
        println!(
            "| {v} | {s}×{s} | {} | {} | {} | {} |",
            cap(EccLevel::Low),
            cap(EccLevel::Medium),
            cap(EccLevel::Quartile),
            cap(EccLevel::High),
            s = ver.size()
        );
    }
}
