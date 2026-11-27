//! Keyword presets: listing, names, validation and the file operations behind Manage Presets.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use klassifier::presets::{
    check_preset_text, current_name, delete_preset, duplicate_preset, free_name, leave_action, list_presets,
    menu_presets, name_problem, read_hidden, read_preset_text, rename_preset, retarget, save_preset, set_hidden, Leave,
    Pending, Preset,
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

#[test]
fn name_rules() {
    let p = [preset("General", true), preset("Beach", false), preset("Backstage", false)];
    let problem = |name: &str| name_problem(name, &p, None);
    assert_eq!(problem("").as_deref(), Some("Enter a name."));
    assert_eq!(problem("   ").as_deref(), Some("Enter a name."));
    for name in [" Shore", "Shore ", ".Shore", "Shore."] {
        assert_eq!(problem(name).as_deref(), Some("A name can't start or end with a space or a dot."), "{name:?}");
    }
    for name in ["a/b", "a\\b", "a:b", "a*b", "a?b", "a\"b", "a<b", "a>b", "a|b", "a\tb"] {
        assert_eq!(
            problem(name).as_deref(),
            Some("A name can't contain / \\ : * ? \" < > | or control characters."),
            "{name:?}"
        );
    }
    for name in ["CON", "nul", "Com1", "lpt9", "aux.txt"] {
        assert_eq!(problem(name), Some(format!("\"{name}\" is a reserved name on Windows.")), "{name:?}");
    }
    assert_eq!(problem("console"), None);
    assert_eq!(problem(&"x".repeat(101)).as_deref(), Some("Keep the name to 100 characters or fewer."));
    assert_eq!(problem(&"x".repeat(100)), None);
    assert_eq!(problem("general").as_deref(), Some("There's already a preset called \"General\"."));
    assert_eq!(name_problem("backstage", &p, Some("Backstage")), None, "a case-only rename of itself");
    assert_eq!(
        name_problem("general", &p, Some("Beach")).as_deref(),
        Some("There's already a preset called \"General\".")
    );
    assert_eq!(problem("Shore"), None);
}

#[test]
fn saves_atomically_and_lists_the_result() {
    let (_root, builtin, user) = folders();
    let path = save_preset(&user, "Shore", "dog\ncat", true).unwrap();
    assert_eq!(path, user.join("Shore.txt"));
    assert_eq!(fs::read_to_string(&path).unwrap(), "dog\ncat\n");
    save_preset(&user, "Shore", "sea\n", false).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "sea\n");
    let left: Vec<_> = fs::read_dir(&user).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(left, [std::ffi::OsString::from("Shore.txt")]);
    assert_eq!(names(&list_presets(&builtin, &user).presets), ["Shore"]);
}

#[test]
fn save_failure_keeps_the_old_file() {
    let (_root, _, user) = folders();
    save_preset(&user, "Shore", "old\n", true).unwrap();
    // A folder where the temp file goes: the save can't write it.
    fs::create_dir(user.join(".Shore.saving")).unwrap();
    assert!(save_preset(&user, "Shore", "new\n", false).is_err());
    assert_eq!(fs::read_to_string(user.join("Shore.txt")).unwrap(), "old\n");
}

#[test]
fn renames_including_case_only() {
    let (_root, builtin, user) = folders();
    write_files(&builtin, &["General.txt"]);
    write_files(&user, &["Beach.txt", "Other.txt"]);
    let listing = list_presets(&builtin, &user).presets;
    let beach = listing.iter().find(|p| p.name == "Beach").unwrap().clone();
    let lower = rename_preset(&beach, "beach").unwrap();
    assert_eq!((lower.name.as_str(), lower.path.clone()), ("beach", user.join("beach.txt")));
    let files: Vec<String> =
        fs::read_dir(&user).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    assert!(files.contains(&"beach.txt".to_string()) && !files.contains(&"Beach.txt".to_string()), "{files:?}");
    let shore = rename_preset(&lower, "Shore").unwrap();
    assert_eq!(fs::read_to_string(&shore.path).unwrap(), "label\n");
    assert!(!lower.path.exists());
    assert_eq!(rename_preset(&shore, "Other").unwrap_err().kind(), io::ErrorKind::AlreadyExists);
    assert!(shore.path.exists());
    assert_eq!(rename_preset(&listing[0], "Mine").unwrap_err().kind(), io::ErrorKind::PermissionDenied);
}

#[test]
fn leaving_saves_drops_or_asks() {
    // leave_action(dirty, has a problem, a new preset with nothing typed)
    assert_eq!(leave_action(false, false, false), Leave::Go);
    assert_eq!(leave_action(false, true, false), Leave::Go, "nothing to save");
    assert_eq!(leave_action(true, false, false), Leave::SaveFirst);
    assert_eq!(leave_action(true, true, false), Leave::Ask, "can't be saved: keep editing or discard");
    assert_eq!(leave_action(true, true, true), Leave::DropDraft, "an empty new preset goes quietly");
}

#[test]
fn saving_a_new_preset_never_replaces_a_file() {
    let (_root, _, user) = folders();
    fs::create_dir_all(&user).unwrap();
    fs::write(user.join("Shore.txt"), "theirs\n").unwrap();
    let err = save_preset(&user, "Shore", "mine\n", true).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::AlreadyExists);
    assert_eq!(fs::read_to_string(user.join("Shore.txt")).unwrap(), "theirs\n");
    assert!(!user.join(".Shore.saving").exists());
}

#[test]
fn retarget_follows_the_clicked_preset_after_a_relist() {
    // A new preset "Backstage" was last; saving it sorts it before "Roller Derby".
    let before =
        [preset("General", true), preset("Nature", true), preset("Roller Derby", false), preset("Backstage", false)];
    let after =
        [preset("General", true), preset("Nature", true), preset("Backstage", false), preset("Roller Derby", false)];
    assert_eq!(retarget(Pending::Select(2), &before, &after), Some(Pending::Select(3)));
    assert_eq!(retarget(Pending::Select(0), &before, &after), Some(Pending::Select(0)));
    assert_eq!(retarget(Pending::New, &before, &after), Some(Pending::New));
    assert_eq!(retarget(Pending::Close, &before, &after), Some(Pending::Close));
    // The clicked preset is gone (a discarded draft): nothing to select.
    assert_eq!(
        retarget(Pending::Select(3), &before, &after[..3]),
        Some(Pending::Select(2)),
        "Backstage is still there"
    );
    assert_eq!(retarget(Pending::Select(2), &before, &after[..3]), None, "Roller Derby is gone");
}

#[test]
fn hidden_builtins_are_remembered_in_the_user_folder() {
    let (_root, _, user) = folders();
    assert!(read_hidden(&user).is_empty(), "no file yet");
    set_hidden(&user, "Wedding", true).unwrap();
    set_hidden(&user, "Sports", true).unwrap();
    set_hidden(&user, "wedding", true).unwrap();
    assert_eq!(read_hidden(&user), ["Wedding", "Sports"], "once each, ignoring case");
    set_hidden(&user, "WEDDING", false).unwrap();
    assert_eq!(read_hidden(&user), ["Sports"]);
    // Not a preset file: list_presets doesn't see it.
    assert!(list_presets(&user, &user).presets.is_empty());
}

#[test]
fn the_menu_leaves_out_hidden_builtins_only() {
    let presets = [preset("General", true), preset("Wedding", true), preset("wedding party", false)];
    let names = |p: Vec<Preset>| p.into_iter().map(|p| p.name).collect::<Vec<_>>();
    assert_eq!(names(menu_presets(&presets, &["wedding".to_string()])), ["General", "wedding party"]);
    assert_eq!(names(menu_presets(&presets, &[])), ["General", "Wedding", "wedding party"]);
    // A user preset isn't hidden by a name in the file.
    assert_eq!(names(menu_presets(&presets, &["wedding party".to_string()])), ["General", "Wedding", "wedding party"]);
}

#[test]
fn every_builtin_preset_is_valid() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../Klassifier.lrplugin/label-sets");
    let listing = list_presets(&dir, &dir.join("no-user-folder"));
    assert_eq!(
        names(&listing.presets),
        ["General", "Cleanup", "Nature and Animals", "People and Events", "Places and Travel", "Sports"]
    );
    for preset in &listing.presets {
        let text = read_preset_text(&preset.path).unwrap();
        assert_eq!(check_preset_text(&text), None, "{}", preset.name);
    }
}
