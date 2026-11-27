//! Keyword presets: listing, names, validation and the file operations behind Manage Presets.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use klassifier::presets::{
    check_preset_text, current_name, delete_preset, duplicate_preset, free_name, list_presets, read_preset_text, Preset,
};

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

#[test]
fn free_names_count_up_ignoring_case() {
    let p = [preset("Untitled", false), preset("untitled 2", false)];
    assert_eq!(free_name("Untitled", &p), "Untitled 3");
    assert_eq!(free_name("Beach", &p), "Beach");
}

#[test]
fn duplicates_into_the_user_folder() {
    let (_root, builtin, user) = folders();
    fs::create_dir_all(&builtin).unwrap();
    fs::write(builtin.join("General.txt"), "a\nb\n").unwrap();
    let listing = list_presets(&builtin, &user).presets;
    let general = listing[0].clone();
    let copy = duplicate_preset(&general, &user, &listing).unwrap();
    assert_eq!((copy.name.as_str(), copy.builtin), ("General copy", false));
    assert_eq!(copy.path, user.join("General copy.txt"));
    assert_eq!(fs::read_to_string(user.join("General copy.txt")).unwrap(), "a\nb\n");
    let again = duplicate_preset(&general, &user, &list_presets(&builtin, &user).presets).unwrap();
    assert_eq!(again.name, "General copy 2");
    assert_eq!(fs::read_to_string(builtin.join("General.txt")).unwrap(), "a\nb\n");
}

#[test]
fn deletes_only_user_presets() {
    let (_root, builtin, user) = folders();
    write_files(&builtin, &["General.txt"]);
    write_files(&user, &["Beach.txt"]);
    let listing = list_presets(&builtin, &user).presets;
    assert_eq!(delete_preset(&listing[0]).unwrap_err().kind(), io::ErrorKind::PermissionDenied);
    assert!(builtin.join("General.txt").exists());
    delete_preset(&listing[1]).unwrap();
    assert!(!user.join("Beach.txt").exists());
}

#[test]
fn file_ops_fail_cleanly() {
    let (root, builtin, _) = folders();
    write_files(&builtin, &["General.txt"]);
    // The user folder's path is a regular file: nothing can be created in it.
    let user = root.path().join("not-a-folder");
    fs::write(&user, "x").unwrap();
    let listing = list_presets(&builtin, &user).presets;
    assert!(duplicate_preset(&listing[0], &user, &listing).is_err());
    assert_eq!(fs::read_to_string(&user).unwrap(), "x");
}

#[test]
fn preset_text_reads_bom_and_crlf() {
    let (_root, _, user) = folders();
    fs::create_dir_all(&user).unwrap();
    let file = user.join("Notepad.txt");
    fs::write(&file, "\u{feff}dog\r\ncat\r\n").unwrap();
    assert_eq!(read_preset_text(&file).unwrap(), "dog\ncat\n");
}

#[test]
fn problem_line_numbers_count_comments_and_blanks() {
    assert_eq!(
        check_preset_text("# c\n\ndog\nbird =>\n").as_deref(),
        Some("Line 4: empty keyword name after \"=>\" in \"bird =>\" (expected e.g. \"Wildlife > Bird\")")
    );
    assert_eq!(check_preset_text("=> Wildlife").as_deref(), Some("Line 1: no label before \"=>\" in \"=> Wildlife\""));
    assert_eq!(check_preset_text("dog\nBird => Wildlife > Bird\n"), None);
    assert_eq!(check_preset_text("dog\r\nbird =>").as_deref().map(|p| &p[..7]), Some("Line 2:"));
}

#[test]
fn no_labels_is_a_problem() {
    for text in ["", "\n\n", "# only a comment\n", "  \n\t\n"] {
        assert_eq!(check_preset_text(text).as_deref(), Some("Add at least one keyword, one per line."), "{text:?}");
    }
}

#[test]
fn checks_a_long_preset_quickly() {
    let text = "dog\nBird => Wildlife > Bird\n".repeat(5000);
    let start = std::time::Instant::now();
    assert_eq!(check_preset_text(&text), None);
    assert!(start.elapsed() < std::time::Duration::from_millis(50), "{:?}", start.elapsed());
}
