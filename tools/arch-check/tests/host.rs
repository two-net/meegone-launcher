//! Runs the host rules of ADR 0045 on this repository: the frame the Rust app writes is the one
//! the home views read, and the shipped Java shows no system toast. CI fails if either is
//! broken.

use std::path::{Path, PathBuf};

use arch_check::Violation;
use arch_check::host::{FRAME_JAVA, FRAME_RUST, frame_violations, toast_violations};
use arch_check::l10n::{read, shipped_java_files};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn assert_none(violations: &[Violation], broken: &str) {
    assert!(
        violations.is_empty(),
        "{broken}:\n{}",
        violations
            .iter()
            .map(|violation| format!("  - {violation}\n"))
            .collect::<String>()
    );
}

#[test]
fn the_host_reads_the_frame_the_rust_app_writes() {
    // ADR 0034
    assert_none(
        &frame_violations(&read(&root(), FRAME_RUST), &read(&root(), FRAME_JAVA)),
        "the frame's two sides disagree",
    );
}

#[test]
fn the_shipped_java_shows_no_system_toast() {
    // ANIM-28, ADR 0045
    let sources: Vec<(String, String)> = shipped_java_files(&root())
        .expect("the Java sources can be listed")
        .into_iter()
        .map(|file| {
            let text = read(&root(), &file);
            (file, text)
        })
        .collect();
    assert!(!sources.is_empty(), "the shipped Java wasn't read");
    assert_none(
        &toast_violations(&sources),
        "the shipped Java shows a system toast",
    );
}
