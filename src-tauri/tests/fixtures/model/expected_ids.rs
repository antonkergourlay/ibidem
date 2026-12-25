//! Reference token ids of the fixture texts, produced by the `tokenizers` crate 0.23.2 (the
//! library the compact tokenizer of `src-tauri/src/model/tokenizer.rs` reproduces). Not part of
//! the app build: see `README.md` for how to run it.
//!
//! Usage: `expected_ids <tokenizer.json> <texts.json> <output.json>`. The output is a JSON array
//! with, for each text, the ids of `Tokenizer::encode(text, false)`.

use std::fs;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 4 {
        eprintln!("usage: expected_ids <tokenizer.json> <texts.json> <output.json>");
        std::process::exit(2);
    }
    let tokenizer = tokenizers::Tokenizer::from_file(&args[1]).expect("tokenizer");
    let texts: Vec<String> =
        serde_json::from_slice(&fs::read(&args[2]).expect("texts")).expect("texts json");
    let ids: Vec<Vec<u32>> = texts
        .iter()
        .map(|text| tokenizer.encode(text.as_str(), false).expect("encode").get_ids().to_vec())
        .collect();
    let mut out = serde_json::to_string(&ids).expect("json");
    out.push('\n');
    fs::write(&args[3], out).expect("write");
}
