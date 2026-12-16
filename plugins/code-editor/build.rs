//! Turns on `cfg(grammars)` when the tree-sitter grammars are wanted and can be built: the `tree-sitter` feature on a target
//! that is not wasm32 (a grammar is a C library). Elsewhere highlighting falls back to plain text, or to `syntect`.

fn main() {
    println!("cargo::rustc-check-cfg=cfg(grammars)");
    let wanted = std::env::var_os("CARGO_FEATURE_TREE_SITTER").is_some();
    let wasm = std::env::var("CARGO_CFG_TARGET_FAMILY")
        .is_ok_and(|family| family.split(',').any(|f| f == "wasm"));
    if wanted && !wasm {
        println!("cargo::rustc-cfg=grammars");
    }
}
