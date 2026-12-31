//! The word tables are whole (S-UI-006).

#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use afe_lock_core::LANGUAGES;

fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// The `%{name}` gaps of some words.
fn gaps(words: &str) -> BTreeSet<&str> {
    words
        .split("%{")
        .skip(1)
        .filter_map(|rest| rest.split('}').next())
        .collect()
}

fn sources(folder: &Path, found: &mut String) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            sources(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs") {
            found.push_str(&fs::read_to_string(path).unwrap());
        }
    }
}

#[test]
fn test_t_gui_143_every_language_has_every_word_with_the_same_gaps() {
    let folder = crates().join("core/locales");
    let tables: BTreeMap<String, BTreeMap<String, String>> =
        rust_i18n_support::load_locales(folder.to_str().unwrap(), |_| false);
    let english = &tables["en"];
    for (_, code, _) in LANGUAGES {
        let table = &tables[code];
        let missing: Vec<_> = english.keys().filter(|k| !table.contains_key(*k)).collect();
        let extra: Vec<_> = table.keys().filter(|k| !english.contains_key(*k)).collect();
        assert!(missing.is_empty(), "{code} misses {missing:?}");
        assert!(extra.is_empty(), "{code} alone has {extra:?}");
        for (key, words) in english {
            assert_eq!(gaps(&table[key]), gaps(words), "{code} {key}");
            assert!(!table[key].trim().is_empty(), "{code} {key} is empty");
        }
    }

    // Every key the program names is there: a missing one would show as itself.
    let areas: BTreeSet<&str> = english.keys().filter_map(|k| k.split('.').next()).collect();
    let mut code = String::new();
    for name in ["app", "android", "core", "desktop", "ui"] {
        sources(&crates().join(name).join("src"), &mut code);
    }
    let unknown: BTreeSet<&str> = code
        .split('"')
        .filter(|literal| {
            let key = literal
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'.'));
            key && literal
                .split_once('.')
                .is_some_and(|(area, rest)| areas.contains(area) && !rest.is_empty())
        })
        // A counted word is named without its `.one` and `.other`.
        .filter(|key| !english.contains_key(*key) && !english.contains_key(&format!("{key}.other")))
        .collect();
    assert!(unknown.is_empty(), "no words for {unknown:?}");
}
