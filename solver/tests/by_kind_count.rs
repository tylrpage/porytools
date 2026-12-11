//! The by-kind count (ADR 0009, "How a session checks itself"): every place the solver's rules
//! ask what kind a card is, against the list in `by_kind_reads.md` beside this file.
//!
//! A place is a file under `src/solver/`, the function the read sits in, and the read; the list
//! holds how many reads of it the function makes. More reads than listed fails (a new by-kind
//! read: justify it in the list, or judge the card by what its effect does), and so do fewer
//! (the list only shrinks: take the entry out or lower its count). Tests and card files are not
//! counted, nor the engine and the card DSL: a card's kind is theirs to read.
//!
//! `BY_KIND=print` prints every place found, in the list's row format.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The reads that ask what kind a card is: the card data's kind and Trainer subtype, and the
/// card file's effect variants that carry nothing but the kind (or whose script is ignored).
const READS: [&str; 14] = [
    "Kind::Pokemon",
    "Kind::Energy",
    "Kind::Trainer",
    "is_tool",
    "is_stadium",
    "is_supporter",
    "is_basic_pokemon",
    ".trainer",
    "CardEffect::Tool",
    "CardEffect::Stadium",
    "CardEffect::Item(_)",
    "CardEffect::Supporter(_)",
    "CardEffect::Energy(_)",
    "CardEffect::Pokemon(_)",
];

/// (file, function, read) → how many times.
type Places = BTreeMap<(String, String, String), u32>;

fn rules_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src").join("solver")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            // The solver's own unit tests.
            if path.file_name().is_some_and(|n| n == "tests") {
                continue;
            }
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs")
            && path.file_name().is_some_and(|n| n != "tests.rs")
        {
            out.push(path);
        }
    }
}

fn indent(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// A `fn` item's name, when the line starts one.
fn fn_name(code: &str) -> Option<&str> {
    let at = code.find("fn ")?;
    let before = &code[..at];
    let item = before
        .split_whitespace()
        .all(|w| matches!(w, "pub" | "const" | "async" | "unsafe" | "extern") || w.starts_with("pub("));
    if !item {
        return None;
    }
    let rest = &code[at + 3..];
    let end = rest
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(rest.len());
    (end > 0).then(|| &rest[..end])
}

fn ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Whether the pattern at `at` is the read itself, not part of a longer name (`ChoiceKind::`,
/// `trainers`).
fn read_at(code: &str, pattern: &str, at: usize) -> bool {
    let before = code[..at].chars().next_back();
    let after = code[at + pattern.len()..].chars().next();
    (pattern.starts_with('.') || before.is_none_or(|c| !ident(c))) && after.is_none_or(|c| !ident(c))
}

fn scan() -> Places {
    let root = rules_dir();
    let mut files = Vec::new();
    rust_files(&root, &mut files);
    let mut places = Places::new();
    for path in files {
        let rel = path
            .strip_prefix(&root)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        let text = std::fs::read_to_string(&path).unwrap();
        let mut fns: Vec<(usize, String)> = Vec::new();
        let mut test_mod: Option<usize> = None;
        for line in text.lines() {
            let code = line.split("//").next().unwrap();
            let trimmed = code.trim();
            if trimmed.is_empty() {
                continue;
            }
            let at = indent(line);
            if let Some(start) = test_mod {
                if trimmed == "}" && at == start {
                    test_mod = None;
                }
                continue;
            }
            if trimmed.starts_with("mod tests") && trimmed.ends_with('{') {
                test_mod = Some(at);
                continue;
            }
            if trimmed == "}" {
                fns.retain(|(i, _)| *i < at);
                continue;
            }
            if let Some(name) = fn_name(trimmed) {
                fns.retain(|(i, _)| *i < at);
                fns.push((at, name.to_string()));
            }
            let function = fns.last().map_or("(top level)".to_string(), |(_, n)| n.clone());
            for pattern in READS {
                let count = code
                    .match_indices(pattern)
                    .filter(|(i, _)| read_at(code, pattern, *i))
                    .count();
                if count > 0 {
                    *places
                        .entry((rel.clone(), function.clone(), pattern.to_string()))
                        .or_default() += count as u32;
                }
            }
        }
    }
    places
}

const GROUPS: [&str; 2] = ["## A limit of the game", "## Needs the owner's judgment"];

/// The list: its table rows, `| file | function | read | count | reason |`, under one of the
/// two group headings.
fn listed() -> Places {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("by_kind_reads.md");
    let text = std::fs::read_to_string(&path).unwrap();
    let mut group: Option<&str> = None;
    let mut places = Places::new();
    for (n, line) in text.lines().enumerate() {
        if line.starts_with("## ") {
            group = Some(line);
            assert!(
                GROUPS.contains(&line),
                "by_kind_reads.md:{}: unknown group {line:?}",
                n + 1
            );
            continue;
        }
        if !line.starts_with('|') {
            continue;
        }
        let cells: Vec<&str> = line.trim_matches('|').split('|').map(str::trim).collect();
        if cells[0] == "File" || cells[0].starts_with("---") {
            continue;
        }
        assert!(
            group.is_some(),
            "by_kind_reads.md:{}: a row before the first group",
            n + 1
        );
        assert_eq!(
            cells.len(),
            5,
            "by_kind_reads.md:{}: a row is file | function | read | count | reason",
            n + 1
        );
        let [file, function, read, count, reason] = [cells[0], cells[1], cells[2], cells[3], cells[4]];
        assert!(!reason.is_empty(), "by_kind_reads.md:{}: no reason", n + 1);
        let unquote = |s: &str| s.trim_matches('`').to_string();
        let key = (unquote(file), unquote(function), unquote(read));
        let count: u32 = count
            .parse()
            .unwrap_or_else(|_| panic!("by_kind_reads.md:{}: count {count:?}", n + 1));
        assert!(
            places.insert(key, count).is_none(),
            "by_kind_reads.md:{}: listed twice",
            n + 1
        );
    }
    places
}

#[test]
fn every_by_kind_read_is_listed() {
    let found = scan();
    if std::env::var("BY_KIND").as_deref() == Ok("print") {
        for ((file, function, read), n) in &found {
            println!("| `{file}` | `{function}` | `{read}` | {n} | |");
        }
    }
    let listed = listed();
    let mut wrong = Vec::new();
    for (key, &n) in &found {
        let (file, function, read) = key;
        let want = listed.get(key).copied().unwrap_or(0);
        if n > want {
            wrong.push(format!(
                "{file}, fn {function}: {n} `{read}` read(s), the list holds {want}. Judge the card by what \
                 its effect does on this board, or justify the read in tests/by_kind_reads.md."
            ));
        }
    }
    for (key, &want) in &listed {
        let (file, function, read) = key;
        let n = found.get(key).copied().unwrap_or(0);
        if n < want {
            wrong.push(format!(
                "{file}, fn {function}: the list holds {want} `{read}` read(s), the code makes {n}. The list only \
                 shrinks: lower the count or take the entry out of tests/by_kind_reads.md."
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "the by-kind count (ADR 0009):\n{}",
        wrong.join("\n")
    );
}
