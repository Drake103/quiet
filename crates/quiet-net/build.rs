//! The build, for a server and a client to compare before they play: two programs whose simulations are built from
//! different code predict differently. It is a hash (FNV-1a, 64 bits) of what the simulation and the wire are built
//! from: every file under this crate's `src` and the engine's, by its path from this crate, then both manifests and
//! the workspace's lock file (the dependencies' versions), each with carriage returns taken out, so that a checkout
//! on Windows and one on Linux of the same code agree (`docs/specs/network.md#joining`).
//!
//! From berlin, `crates/sim/build.rs`, commit 9cf07c3. Changed: it hashes two crates' sources, this one's and
//! `quiet-engine`'s, where berlin's hashed its simulation's alone.

use std::path::{Path, PathBuf};
use std::{env, fs};

fn main() {
    let crate_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let engine_dir = crate_dir.join("../quiet-engine");
    let mut files = Vec::new();
    gather(&crate_dir.join("src"), &mut files);
    gather(&engine_dir.join("src"), &mut files);
    files.sort();
    files.push(crate_dir.join("Cargo.toml"));
    files.push(engine_dir.join("Cargo.toml"));
    files.push(crate_dir.join("../../Cargo.lock"));
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for file in &files {
        let name = file.strip_prefix(&crate_dir).unwrap_or(file).to_string_lossy().replace('\\', "/");
        let bytes = fs::read(file).unwrap_or_else(|error| panic!("{}: {error}", file.display()));
        for byte in name.bytes().chain(bytes.into_iter().filter(|&byte| byte != b'\r')) {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        println!("cargo:rerun-if-changed={}", file.display());
    }
    println!("cargo:rerun-if-changed=src");
    println!("cargo:rerun-if-changed=../quiet-engine/src");
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo sets it")).join("build.txt");
    fs::write(out, format!("0x{hash:016x}")).expect("the build's hash is written");
}

/// Every file under `dir`, at any depth.
fn gather(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap_or_else(|error| panic!("{}: {error}", dir.display())) {
        let path = entry.expect("a directory entry").path();
        if path.is_dir() {
            gather(&path, files);
        } else {
            files.push(path);
        }
    }
}
