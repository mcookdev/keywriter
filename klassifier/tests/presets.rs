//! Keyword presets: listing, names, validation and the file operations behind Manage Presets.

use std::fs;
use std::path::{Path, PathBuf};

use klassifier::presets::{current_name, list_presets, Preset};

fn write_files(dir: &Path, names: &[&str]) {
    fs::create_dir_all(dir).unwrap();
    for name in names {
        fs::write(dir.join(name), "label\n").unwrap();
    }
}

fn names(presets: &[Preset]) -> Vec<String> {
    presets.iter().map(|p| p.name.clone()).collect()
}

/// A temp root with its built-in and user folder paths (neither created).
fn folders() -> (tempfile::TempDir, PathBuf, PathBuf) {
    let root = tempfile::tempdir().unwrap();
    let (builtin, user) = (root.path().join("label-sets"), root.path().join("user"));
    (root, builtin, user)
}

#[test]
fn lists_builtins_then_user_presets() {
    let (_root, builtin, user) = folders();
    write_files(&builtin, &["Nature.txt", "General.txt", "city.TXT", "notes.md"]);
    fs::create_dir(builtin.join("folder.txt")).unwrap();
    write_files(&user, &["Birds.txt", "apple.txt"]);
    let l = list_presets(&builtin, &user);
    assert_eq!(names(&l.presets), ["General", "city", "Nature", "apple", "Birds"]);
    assert!(l.presets[..3].iter().all(|p| p.builtin) && l.presets[3..].iter().all(|p| !p.builtin));
    assert_eq!(l.presets[0].path, builtin.join("General.txt"));
    assert_eq!(l.presets[3].path, user.join("apple.txt"));
    assert!(l.renamed.is_empty());
}

#[test]
fn legacy_clash_is_renamed_to_mine() {
    let (_root, builtin, user) = folders();
    write_files(&builtin, &["General.txt"]);
    fs::create_dir_all(&user).unwrap();
    fs::write(user.join("general.txt"), "mine\n").unwrap();
    let l = list_presets(&builtin, &user);
    assert_eq!(names(&l.presets), ["General", "general (mine)"]);
    assert_eq!(l.renamed, [("general".to_string(), "general (mine)".to_string())]);
    assert_eq!(fs::read_to_string(user.join("general (mine).txt")).unwrap(), "mine\n");
    assert!(!user.join("general.txt").exists());
    assert_eq!(l.presets[1].path, user.join("general (mine).txt"));
    // Listing again renames nothing.
    assert!(list_presets(&builtin, &user).renamed.is_empty());
}

#[test]
fn legacy_clash_takes_the_next_mine_name() {
    let (_root, builtin, user) = folders();
    write_files(&builtin, &["General.txt"]);
    write_files(&user, &["General.txt", "General (mine).txt"]);
    let l = list_presets(&builtin, &user);
    assert_eq!(
        names(&l.presets),
        ["General", "General (mine 2)", "General (mine)"],
        "by name: \" \" sorts before \")\""
    );
    assert_eq!(l.renamed, [("General".to_string(), "General (mine 2)".to_string())]);
}

#[test]
fn missing_folders_list_nothing() {
    let (_root, builtin, user) = folders();
    let l = list_presets(&builtin, &user);
    assert!(l.presets.is_empty() && l.renamed.is_empty());
}

fn preset(name: &str, builtin: bool) -> Preset {
    Preset { name: name.into(), path: PathBuf::from(format!("/p/{name}.txt")), builtin }
}

#[test]
fn current_name_follows_renames() {
    let presets = [preset("General", true), preset("General (mine)", false), preset("Beach", false)];
    let r = vec![("General".to_string(), "General (mine)".to_string())];
    assert_eq!(current_name(Some("General"), &r, &presets).as_deref(), Some("General (mine)"));
    assert_eq!(current_name(Some("Beach"), &r, &presets).as_deref(), Some("Beach"));
    assert_eq!(current_name(Some("Gone"), &r, &presets), None);
    assert_eq!(current_name(None, &r, &presets), None);
    let chain = vec![("a".to_string(), "b".to_string()), ("b".to_string(), "Beach".to_string())];
    assert_eq!(current_name(Some("a"), &chain, &presets).as_deref(), Some("Beach"));
}
