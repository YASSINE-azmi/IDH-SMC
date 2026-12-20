//! Reed–Solomon decoding latency, up to a version-80-sized codeword.
//!
//! Run with `cargo bench --bench rs`.

use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use idh_smc::__private::{rs_decode, rs_encode};
use std::hint::black_box;

/// Symbols in a version-80 codeword (about 14 KB of modules, 16 bits per symbol).
const V80_SYMBOLS: usize = 7000;

fn rng(seed: &mut u64) -> u64 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    *seed
}

fn codeword(total: usize, parity: usize, errors: usize, seed: &mut u64) -> Vec<u16> {
    let data: Vec<u16> = (0..total - parity).map(|_| rng(seed) as u16).collect();
    let mut cw = [data.clone(), rs_encode(&data, parity)].concat();
    let mut positions: Vec<usize> = (0..total).collect();
    for i in 0..errors {
        let j = i + (rng(seed) as usize) % (total - i);
        positions.swap(i, j);
        cw[positions[i]] ^= (rng(seed) as u16) | 1;
    }
    cw
}

fn bench_decode(c: &mut Criterion) {
    let mut group = c.benchmark_group("rs_decode");
    group.sample_size(20);
    let mut seed = 0x1D4_5AC;
    for (label, total) in [
        ("1KB-codeword", 512),
        ("4KB-codeword", 2048),
        ("V80", V80_SYMBOLS),
    ] {
        for pct in [10, 25, 40, 60] {
            let parity = total * pct / 100;
            for damage in [0, parity / 2] {
                let clean = codeword(total, parity, damage, &mut seed);
                let id = format!("{label}/parity{pct}%/errors{damage}");
                group.bench_function(BenchmarkId::from_parameter(id), |b| {
                    b.iter_batched(
                        || clean.clone(),
                        |mut cw| black_box(rs_decode(&mut cw, parity, &[]).unwrap()),
                        criterion::BatchSize::LargeInput,
                    );
                });
            }
        }
    }
    group.finish();
}

criterion_group!(benches, bench_decode);
criterion_main!(benches);
