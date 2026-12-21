//! The browser demo's benchmark, run natively for comparison:
//!
//! ```text
//! cargo run -p idh-wasm --release --example bench_native
//! ```

use idh_smc::EccLevel;
use idh_wasm::core::bench;

fn median(mut xs: Vec<f64>) -> f64 {
    xs.sort_by(f64::total_cmp);
    xs[xs.len() / 2]
}

fn main() {
    println!("| Version | Damage | Encode | Decode |\n|---|---|---|---|");
    for v in [10, 40, 80] {
        for damage in [false, true] {
            let runs: Vec<_> = (0..5)
                .map(|_| bench(v, EccLevel::Medium, damage).expect("benchmark decodes"))
                .collect();
            let enc = median(runs.iter().map(|r| r.encode_ms).collect());
            let dec = median(runs.iter().map(|r| r.decode_ms).collect());
            let d = if damage { "damaged" } else { "clean" };
            println!("| {v} | {d} | {enc:.1} ms | {dec:.1} ms |");
        }
    }
}
