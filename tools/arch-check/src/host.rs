//! The rules that keep the Java host drawing what the Rust app says (ADR 0034, ADR 0045):
//!
//! - the frame the Rust app writes and the one the host reads are the same size, every slot
//!   the host reads is inside it, and the table that documents the slots in `src/android.rs`
//!   covers each slot once, in order. A frame of the wrong size fails as the host reads it;
//! - the shipped Java shows no system toast: a brief message is MeeGone's own, which takes the
//!   theme, holds as long as the accessibility settings ask and may offer Undo (ANIM-28).
//!
//! The rules are pure functions over source text. `tests/host.rs` runs them on this repository.

use std::collections::BTreeMap;

use crate::Violation;
use crate::a11y::{java_code_only, line_of};
use crate::security::words;

/// The Rust side of the frame: `src/android.rs`.
pub const FRAME_RUST: &str = "src/android.rs";
/// The host side of the frame: the home views, which read it.
pub const FRAME_JAVA: &str = "android/app/src/main/java/io/github/twonet/meegone/HomeViews.java";

/// The number after `name = ` in `text`, such as a constant's value.
fn constant(text: &str, name: &str) -> Option<i64> {
    let after = |pattern: String| text.find(&pattern).map(|at| at + pattern.len());
    let at = after(format!("{name}: usize = ")).or_else(|| after(format!("{name} = ")))?;
    let digits: String = text[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// The Java `int` constants in `code`, by name: `static final int NAME = 12;`.
fn java_constants(code: &str) -> BTreeMap<String, i64> {
    let mut constants = BTreeMap::new();
    for line in code.lines() {
        let Some(at) = line.find("static final int ") else {
            continue;
        };
        let rest = &line[at + "static final int ".len()..];
        let Some((name, value)) = rest.split_once(" = ") else {
            continue;
        };
        let digits: String = value.chars().take_while(char::is_ascii_digit).collect();
        if let Ok(value) = digits.parse() {
            constants.insert(name.trim().to_owned(), value);
        }
    }
    constants
}

/// The slots each row of the frame's table in `rust` documents, as `(first, last)`, in order.
fn documented(rust: &str) -> Vec<(i64, i64)> {
    rust.lines()
        .filter_map(|line| line.strip_prefix("/// | "))
        .filter_map(|row| row.split(" | ").next())
        .filter_map(|slots| {
            let (first, last) = slots.split_once('–').unwrap_or((slots, slots));
            Some((first.trim().parse().ok()?, last.trim().parse().ok()?))
        })
        .collect()
}

/// Where the frame `rust` writes and the frame `java` reads disagree.
pub fn frame_violations(rust: &str, java: &str) -> Vec<Violation> {
    let mut violations = Vec::new();
    let code = java_code_only(java);
    let (Some(slots), Some(size)) = (constant(rust, "FRAME_SLOTS"), constant(&code, "FRAME_SIZE"))
    else {
        return vec![Violation(format!(
            "`{FRAME_RUST}` must say `FRAME_SLOTS` and `{FRAME_JAVA}` `FRAME_SIZE`, the frame's \
             size on each side (ADR 0034)"
        ))];
    };
    if slots != size {
        violations.push(Violation(format!(
            "the Rust app writes {slots} frame slots but the host reads {size}: \
             `FRAME_SLOTS` in `{FRAME_RUST}` and `FRAME_SIZE` in `{FRAME_JAVA}` must match \
             (ADR 0034)"
        )));
    }
    let constants = java_constants(&code);
    for at in words(&code, "frame") {
        let Some(index) = code[at + "frame".len()..].strip_prefix('[') else {
            continue;
        };
        let name: String = index
            .chars()
            .take_while(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || *c == '_')
            .collect();
        if name.is_empty() {
            continue;
        }
        match constants.get(&name) {
            Some(&slot) if slot < size => {}
            Some(&slot) => violations.push(Violation(format!(
                "`{FRAME_JAVA}:{}` reads slot `{name}`, {slot}, past the frame's {size} slots \
                 (ADR 0034)",
                line_of(&code, at)
            ))),
            None => violations.push(Violation(format!(
                "`{FRAME_JAVA}:{}` reads slot `{name}`, which isn't a constant of the home views \
                 (ADR 0034)",
                line_of(&code, at)
            ))),
        }
    }
    let mut next = 0;
    for (first, last) in documented(rust) {
        if first != next || last < first {
            violations.push(Violation(format!(
                "the frame's table in `{FRAME_RUST}` documents slots {first} to {last} where \
                 slot {next} comes next: each slot needs one row, in order (ADR 0034)"
            )));
        }
        next = last + 1;
    }
    if next != slots {
        violations.push(Violation(format!(
            "the frame's table in `{FRAME_RUST}` documents {next} slots, but the frame has \
             {slots} (ADR 0034)"
        )));
    }
    violations
}

/// Where the shipped Java `sources`, as `(file, text)`, show a system toast.
pub fn toast_violations(sources: &[(String, String)]) -> Vec<Violation> {
    let mut violations = Vec::new();
    for (file, text) in sources {
        let code = java_code_only(text);
        for at in words(&code, "Toast") {
            violations.push(Violation(format!(
                "`{file}:{}` uses the system's `Toast`, which can't take the theme or hold as \
                 long as the accessibility settings ask; show the message with `InAppToast` \
                 (ANIM-28, ADR 0045)",
                line_of(&code, at)
            )));
        }
    }
    violations
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUST: &str = "const FRAME_SLOTS: usize = 3;\n\
        /// | Slot | Holds |\n/// |---|---|\n/// | 0–1 | Two |\n/// | 2 | One |\n";

    fn java(size: usize, read: &str) -> String {
        format!(
            "class HomeViews {{\n    private static final int A = 0;\n    \
             private static final int B = 2;\n    private static final int FRAME_SIZE = {size};\n    \
             void apply() {{ int x = frame[{read}]; }}\n}}\n"
        )
    }

    #[test]
    fn a_matching_frame_passes() {
        assert!(frame_violations(RUST, &java(3, "B")).is_empty());
        assert!(frame_violations(RUST, &java(3, "A + 1")).is_empty());
    }

    #[test]
    fn sizes_that_differ_are_reported() {
        let violations = frame_violations(RUST, &java(4, "B"));
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(
            violations[0]
                .0
                .contains("writes 3 frame slots but the host reads 4")
        );
    }

    #[test]
    fn a_slot_past_the_frame_or_unknown_is_reported() {
        let violations = frame_violations(RUST, &java(2, "B"));
        assert!(
            violations
                .iter()
                .any(|v| v.0.contains("past the frame's 2 slots"))
        );
        let violations = frame_violations(RUST, &java(3, "C"));
        assert!(violations.iter().any(|v| v.0.contains("isn't a constant")));
    }

    #[test]
    fn a_table_with_a_gap_or_too_few_rows_is_reported() {
        let gap = RUST.replace("/// | 0–1 |", "/// | 0 |");
        assert!(!frame_violations(&gap, &java(3, "B")).is_empty());
        let short = RUST.replace("/// | 2 | One |\n", "");
        let violations = frame_violations(&short, &java(3, "B"));
        assert!(violations.iter().any(|v| v.0.contains("documents 2 slots")));
    }

    #[test]
    fn a_system_toast_is_reported_but_not_in_comments() {
        let sources = vec![
            (
                "A.java".to_owned(),
                "class A { void f() { Toast.makeText(c, t, 0).show(); } }".to_owned(),
            ),
            (
                "B.java".to_owned(),
                "// no Toast here\nclass B { InAppToast t; }".to_owned(),
            ),
        ];
        let violations = toast_violations(&sources);
        assert_eq!(violations.len(), 1, "{violations:?}");
        assert!(violations[0].0.contains("A.java:1"));
    }
}
