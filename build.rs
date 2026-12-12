use std::{env, path::PathBuf};
use tree_sitter_generate::{OptLevel, generate_parser_in_directory};

fn main() {
    println!("cargo:rerun-if-changed=grammar");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut cc = cc::Build::new();
    if let Some(headers) = env::var_os("DEP_TREE_SITTER_LANGUAGE_WASM_HEADERS") {
        cc.include(headers);
    }
    let dir = out.join("apex");
    generate_parser_in_directory(
        PathBuf::from("grammar/apex"),
        Some(&dir),
        None::<PathBuf>,
        15,
        None,
        Some("native"),
        true,
        OptLevel::default(),
        &mut Vec::new(),
    )
    .unwrap_or_else(|e| panic!("Cannot generate Apex parser: {e}"));
    cc.file(dir.join("parser.c"));
    cc.flag_if_supported("-std=c11")
        .warnings(false)
        .compile("sfapex");
}
