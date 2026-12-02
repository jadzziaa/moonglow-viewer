//! The toolset's commit the build takes, from the workspace's `Cargo.lock`
//! (`MGV_TOOLSET_REV`): a gallery's pictures are drawn by it, so it keys
//! them.

fn main() {
    let lock = concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.lock");
    println!("cargo:rerun-if-changed={lock}");
    let text = std::fs::read_to_string(lock).unwrap_or_default();
    let rev = text
        .split("[[package]]")
        .find(|p| p.contains("name = \"mg-core\""))
        .and_then(|p| p.lines().find_map(|l| l.trim().strip_prefix("source = \"")))
        .and_then(|s| s.trim_end_matches('"').rsplit_once('#').map(|(_, rev)| rev.to_string()))
        .unwrap_or_else(|| "unknown".into());
    println!("cargo:rustc-env=MGV_TOOLSET_REV={rev}");
}
