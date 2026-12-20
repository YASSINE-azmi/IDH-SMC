//! Golden vectors pin the encoder's output: any change to the matrices produced
//! for these inputs is a format change. Regenerate deliberately with
//! `IDH_BLESS=1 cargo test --test golden`.

use idh_smc::__private::module_crc;
use idh_smc::image::ImageView;
use idh_smc::{EccLevel, Encoder, Matrix, Version};
use std::path::PathBuf;

fn vectors() -> Vec<(&'static str, Matrix)> {
    let kb: Vec<u8> = (0..1024u32).map(|i| i as u8).collect();
    let mut rgb = Vec::new();
    for y in 0..32u32 {
        for x in 0..32u32 {
            rgb.extend([(x * 8) as u8, (y * 8) as u8, ((x ^ y) * 8) as u8]);
        }
    }
    let ecc = |e| Encoder::new().ecc(e);
    vec![
        ("empty", Encoder::new().encode_bytes(b"").unwrap()),
        ("hello", Encoder::new().encode_bytes(b"hello").unwrap()),
        ("1kb-low", ecc(EccLevel::Low).encode_bytes(&kb).unwrap()),
        (
            "1kb-medium",
            ecc(EccLevel::Medium).encode_bytes(&kb).unwrap(),
        ),
        (
            "1kb-quartile",
            ecc(EccLevel::Quartile).encode_bytes(&kb).unwrap(),
        ),
        ("1kb-high", ecc(EccLevel::High).encode_bytes(&kb).unwrap()),
        (
            "image-32x32-rgb",
            Encoder::new()
                .encode_image(&ImageView::rgb8(32, 32, &rgb).unwrap())
                .unwrap(),
        ),
        (
            "version-60",
            Encoder::new()
                .version(Version::new(60).unwrap())
                .encode_bytes(&kb)
                .unwrap(),
        ),
    ]
}

#[test]
fn golden_vectors() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/vectors.txt");
    let actual: String = vectors()
        .into_iter()
        .map(|(name, m)| format!("{name} v{} {:08x}\n", m.version().number(), module_crc(&m)))
        .collect();
    if std::env::var_os("IDH_BLESS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, &actual).unwrap();
    }
    let expected = std::fs::read_to_string(&path).expect("golden file exists");
    assert_eq!(actual, expected.replace("\r\n", "\n"));
}
