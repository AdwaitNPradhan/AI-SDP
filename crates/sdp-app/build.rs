//! Embeds every agent file from the repo's `.claude/agents` folder into the app.

use std::fmt::Write as _;
use std::path::Path;

fn main() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.claude/agents");
    println!("cargo:rerun-if-changed={}", dir.display());
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .expect("read .claude/agents")
        .map(|e| e.expect("agent entry").path())
        .filter(|p| p.extension().is_some_and(|e| e == "md"))
        .collect();
    files.sort();
    let mut out = String::from("pub static BUNDLED: &[(&str, &str)] = &[\n");
    for path in &files {
        let name = path.file_name().expect("file name").to_string_lossy();
        let full = path.canonicalize().expect("agent path");
        writeln!(out, "    ({name:?}, include_str!({:?})),", full.display().to_string()).unwrap();
    }
    out.push_str("];\n");
    let dest = Path::new(&std::env::var("OUT_DIR").expect("OUT_DIR")).join("bundled_agents.rs");
    std::fs::write(dest, out).expect("write bundled_agents.rs");
}
