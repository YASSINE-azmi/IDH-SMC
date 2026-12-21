# Contributing to idh-smc

Thanks for your interest! This document explains how to build, test and document changes.

## Requirements

- Rust stable. The minimum supported Rust version (MSRV) is **1.85** (edition 2024).

## Quality gates

Every change must pass these four commands:

```sh
cargo fmt --all --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps --all-features
```

In Windows PowerShell, set the doc flags first with `$env:RUSTDOCFLAGS = "-D warnings"`, then run `cargo doc --no-deps --all-features`.

## Documentation rules

We follow the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/documentation.html):

- every public item has a one-line summary, then details;
- fallible public functions have an `# Errors` section, and functions that can panic have a `# Panics` section;
- examples are doctests: they must compile and run;
- use intra-doc links (``[`Encoder`]``) rather than plain names;
- private items get a comment wherever the *why* isn't obvious.

These rules are enforced by `#![deny(missing_docs)]`, Clippy's `missing_errors_doc`, `missing_panics_doc` and `doc_markdown` lints, and a warning-free `cargo doc`.

## Engineering rules

- No `unsafe` code (`#![forbid(unsafe_code)]`).
- The coding pipeline (image codec, error correction, matrix codec) uses integer arithmetic only, so output is identical on every platform.
- No array larger than 16 KB on the stack; large tables live on the heap.
- Decoders never panic, whatever the input, and return only payloads verified by Reed–Solomon decoding and a CRC-32 check; anything else is an error.
- Pure Rust, no C dependencies; the crate must build for `wasm32-unknown-unknown`.
- Test thresholds change only through an entry in [`docs/DECISIONS.md`](docs/DECISIONS.md).

## Commits

Conventional commit messages, for example `feat(rs): errors-and-erasures decoding` or `docs: describe the header layout`.

## WebAssembly

The crate must build for `wasm32-unknown-unknown`:

```sh
rustup target add wasm32-unknown-unknown
cargo build --target wasm32-unknown-unknown --all-features
```

## Benchmarks and the browser demo

Native error-correction latency: `cargo bench --bench rs`.

The browser demo lives in `idh-wasm/` (not published). Build it, generate the JavaScript bindings with a `wasm-bindgen-cli` of the same version as the `wasm-bindgen` crate in `Cargo.lock`, and serve it locally:

```sh
cargo build -p idh-wasm --target wasm32-unknown-unknown --release
cargo install wasm-bindgen-cli --version <same as Cargo.lock> --locked
wasm-bindgen --target web --out-dir idh-wasm/web/pkg target/wasm32-unknown-unknown/release/idh_wasm.wasm
cargo run -p idh-wasm --example serve -- idh-wasm/web
```

Then open <http://127.0.0.1:8088>. The Benchmark tab measures encode and decode times in the browser; `cargo run -p idh-wasm --release --example bench_native` runs the same benchmark natively. The demo's Rust logic is tested natively with `cargo test -p idh-wasm --lib --examples`.

The golden vectors also run on `wasm32-wasip1` under wasmtime in CI, to check that encoding is bit-identical on WebAssembly.

## License

By contributing, you agree that your contributions are dual-licensed under MIT OR Apache-2.0, as described in the [README](README.md#license).
