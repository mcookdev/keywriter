//! Keyword presets: the label files the Classify Photos menu offers, and what Manage Presets
//! does to them.
//!
//! Built-in presets are the `.txt` files in the plugin's `label-sets/` folder, which the app
//! never writes. The user's presets are the `.txt` files in their own folder. The file name
//! without `.txt` is the preset's name, unique across both ignoring case.
//!
//! Only `std`: `klassifier-ui` compiles this file in directly, as it does `ui_model.rs`.

use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// The preset listed first, and chosen when the remembered one is gone.
pub const DEFAULT_PRESET: &str = "General";

/// A preset: a `.txt` file in the built-in or the user's folder.
#[derive(Debug, Clone, PartialEq)]
pub struct Preset {
    /// The file name without `.txt`.
    pub name: String,
    pub path: PathBuf,
    /// From the plugin's folder: read-only.
    pub builtin: bool,
}

/// The presets, and the user files renamed while listing them (old name, new name).
#[derive(Debug, Default, PartialEq)]
pub struct Listing {
    pub presets: Vec<Preset>,
    pub renamed: Vec<(String, String)>,
}

/// The `.txt` files directly in `dir`, sorted by path (`read_dir`'s order varies). A missing
/// folder has none.
fn txt_files(dir: &Path, builtin: bool) -> Vec<Preset> {
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let mut found: Vec<Preset> = entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| !t.is_dir()))
        .filter_map(|e| {
            let path = e.path();
            let is_txt = path.extension().is_some_and(|x| x.eq_ignore_ascii_case("txt"));
            let name = path.file_stem()?.to_str()?.to_string();
            (is_txt && !name.is_empty()).then_some(Preset { name, path, builtin })
        })
        .collect();
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
}

fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// The presets in `builtin_dir` and `user_dir`, built-ins first (General first, then by name
/// ignoring case), then the user's by name. A user file named like a built-in (once the way to
/// change one) is renamed on disk to "<name> (mine)", or "(mine 2)" and so on, so both are
/// listed. One that can't be renamed is left out, with a message on stderr.
pub fn list_presets(builtin_dir: &Path, user_dir: &Path) -> Listing {
    let mut presets: Vec<Preset> = Vec::new();
    for preset in txt_files(builtin_dir, true) {
        if !presets.iter().any(|p| same_name(&p.name, &preset.name)) {
            presets.push(preset);
        }
    }
    let user = txt_files(user_dir, false);
    let mut renamed = Vec::new();
    // Names taken by any file, so a "(mine)" name never lands on one.
    let mut taken: Vec<String> = presets.iter().chain(&user).map(|p| p.name.to_lowercase()).collect();
    for mut preset in user {
        if presets.iter().any(|p| p.builtin && same_name(&p.name, &preset.name)) {
            let mine = |n: usize| match n {
                1 => format!("{} (mine)", preset.name),
                n => format!("{} (mine {n})", preset.name),
            };
            let new_name = (1..).map(mine).find(|name| !taken.contains(&name.to_lowercase())).expect("a free name");
            let new_path = user_dir.join(format!("{new_name}.txt"));
            if let Err(e) = fs::rename(&preset.path, &new_path) {
                eprintln!("cannot rename {} to {}: {e}", preset.path.display(), new_path.display());
                continue;
            }
            taken.push(new_name.to_lowercase());
            renamed.push((preset.name, new_name.clone()));
            preset = Preset { name: new_name, path: new_path, builtin: false };
        } else if presets.iter().any(|p| same_name(&p.name, &preset.name)) {
            // Two user files differing only in case (a case-sensitive file system): keep one.
            continue;
        }
        presets.push(preset);
    }
    let key = |p: &Preset| (!p.builtin, !p.name.eq_ignore_ascii_case(DEFAULT_PRESET), p.name.to_lowercase());
    presets.sort_by_key(key);
    Listing { presets, renamed }
}

/// The remembered preset's name now: `remembered` after the renames in `renamed`, in order,
/// if a preset of that name still exists.
pub fn current_name(remembered: Option<&str>, renamed: &[(String, String)], presets: &[Preset]) -> Option<String> {
    let mut name = remembered?.to_string();
    for (old, new) in renamed {
        if *old == name {
            name = new.clone();
        }
    }
    presets.iter().any(|p| p.name == name).then_some(name)
}

/// `base` if no preset has that name (ignoring case), else the first free "base 2", "base 3", ...
pub fn free_name(base: &str, presets: &[Preset]) -> String {
    let taken = |name: &str| presets.iter().any(|p| same_name(&p.name, name));
    (1..)
        .map(|n| if n == 1 { base.to_string() } else { format!("{base} {n}") })
        .find(|name| !taken(name))
        .expect("a free name")
}

/// Copies `source` (built-in or not) to a new user preset "<name> copy" (or "copy 2", ...) in
/// `user_dir`, creating the folder. Never overwrites a file.
pub fn duplicate_preset(source: &Preset, user_dir: &Path, presets: &[Preset]) -> io::Result<Preset> {
    let text = fs::read(&source.path)?;
    let name = free_name(&format!("{} copy", source.name), presets);
    fs::create_dir_all(user_dir)?;
    let path = user_dir.join(format!("{name}.txt"));
    let mut file = OpenOptions::new().write(true).create_new(true).open(&path)?;
    if let Err(e) = file.write_all(&text) {
        drop(file);
        let _ = fs::remove_file(&path);
        return Err(e);
    }
    Ok(Preset { name, path, builtin: false })
}

/// Deletes a user preset's file. Built-in presets can't be deleted.
pub fn delete_preset(preset: &Preset) -> io::Result<()> {
    if preset.builtin {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "built-in presets can't be deleted"));
    }
    fs::remove_file(&preset.path)
}

/// A preset file's text for the editor: any BOM removed, "\r\n" as "\n".
pub fn read_preset_text(path: &Path) -> io::Result<String> {
    let text = fs::read_to_string(path)?;
    Ok(text.strip_prefix('\u{feff}').unwrap_or(&text).replace("\r\n", "\n"))
}

/// `"bird => Wildlife > Bird"` -> `("bird", Some(["Wildlife", "Bird"]))`; `"bird"` -> `("bird", None)`.
/// `line` is trimmed, not blank and not a comment. The classifier (`siglip::read_labels`) and
/// the editor (`check_preset_text`) both read lines with this.
pub fn parse_label_line(line: &str) -> Result<(&str, Option<Vec<String>>), String> {
    let Some((label, keyword)) = line.split_once("=>") else {
        return Ok((line, None));
    };
    let label = label.trim();
    if label.is_empty() {
        return Err(format!("no label before \"=>\" in \"{line}\""));
    }
    let parts: Vec<String> = keyword.split('>').map(|p| p.trim().to_string()).collect();
    if parts.iter().any(|p| p.is_empty()) {
        return Err(format!("empty keyword name after \"=>\" in \"{line}\" (expected e.g. \"Wildlife > Bird\")"));
    }
    Ok((label, Some(parts)))
}

/// The first problem in a preset's text, as the editor shows it ("Line 4: ..."), or None. Lines
/// are read as `siglip::read_labels` reads them: trimmed, blank lines and `#` comments skipped.
pub fn check_preset_text(text: &str) -> Option<String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut labels = 0;
    for (index, line) in text.lines().map(str::trim).enumerate() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Err(e) = parse_label_line(line) {
            return Some(format!("Line {}: {e}", index + 1));
        }
        labels += 1;
    }
    (labels == 0).then(|| "Add at least one keyword, one per line.".to_string())
}

/// The longest preset name, in characters.
const MAX_NAME: usize = 100;

/// Why `name` can't be a preset's name, or None. `current`: the preset being renamed, which
/// `name` may match ignoring case (a case-only rename).
pub fn name_problem(name: &str, presets: &[Preset], current: Option<&str>) -> Option<String> {
    if name.trim().is_empty() {
        return Some("Enter a name.".into());
    }
    let ends = [name.chars().next(), name.chars().last()];
    if ends.iter().flatten().any(|&c| c == ' ' || c == '.') {
        return Some("A name can't start or end with a space or a dot.".into());
    }
    if name.chars().any(|c| "/\\:*?\"<>|".contains(c) || c.is_control()) {
        return Some("A name can't contain / \\ : * ? \" < > | or control characters.".into());
    }
    let stem = name.split('.').next().unwrap_or(name).to_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit()
            && stem.as_bytes()[3] != b'0');
    if reserved {
        return Some(format!("\"{name}\" is a reserved name on Windows."));
    }
    if name.chars().count() > MAX_NAME {
        return Some(format!("Keep the name to {MAX_NAME} characters or fewer."));
    }
    let other = presets.iter().find(|p| same_name(&p.name, name) && !current.is_some_and(|c| same_name(c, &p.name)));
    other.map(|p| format!("There's already a preset called \"{}\".", p.name))
}

/// Saves `text` as the user preset `name` in `user_dir` (creating the folder), with "\n" line
/// ends and a final "\n". Written to ".<name>.saving" first and renamed over the preset, so a
/// failed save leaves the old file as it was. `new`: a preset not on disk yet, which never
/// replaces a file already there (AlreadyExists).
pub fn save_preset(user_dir: &Path, name: &str, text: &str, new: bool) -> io::Result<PathBuf> {
    let mut body = text.replace("\r\n", "\n");
    if !body.ends_with('\n') {
        body.push('\n');
    }
    fs::create_dir_all(user_dir)?;
    let temp = user_dir.join(format!(".{name}.saving"));
    let path = user_dir.join(format!("{name}.txt"));
    if new && path.exists() {
        return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("{} already exists", path.display())));
    }
    fs::write(&temp, body)?;
    fs::rename(&temp, &path).inspect_err(|_| {
        let _ = fs::remove_file(&temp);
    })?;
    Ok(path)
}

/// Renames a user preset's file to `new_name`. A case-only change goes through a temporary
/// name, which case-insensitive file systems need to change the case on disk. Won't replace
/// another file.
pub fn rename_preset(preset: &Preset, new_name: &str) -> io::Result<Preset> {
    if preset.builtin {
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "built-in presets can't be renamed"));
    }
    let dir = preset.path.parent().unwrap_or(Path::new("."));
    let path = dir.join(format!("{new_name}.txt"));
    if same_name(&preset.name, new_name) {
        if preset.name != new_name {
            let temp = dir.join(format!(".{new_name}.renaming"));
            fs::rename(&preset.path, &temp)?;
            fs::rename(&temp, &path)?;
        }
    } else {
        if path.exists() {
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, format!("{} already exists", path.display())));
        }
        fs::rename(&preset.path, &path)?;
    }
    Ok(Preset { name: new_name.to_string(), path, builtin: false })
}

/// What Manage Presets was asked to do, which unsaved changes may hold up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pending {
    Select(usize),
    New,
    Duplicate,
    Close,
}

/// The answer to "Save your changes?".
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Answer {
    Save,
    Discard,
    Cancel,
}

/// The action to run now, or None to stay put (and ask, if there's no answer yet). Without
/// unsaved changes (`dirty`) it goes ahead; with them, after Discard, or after Save once the
/// save succeeded (`saved`).
pub fn after_answer(pending: Pending, answer: Option<Answer>, dirty: bool, saved: bool) -> Option<Pending> {
    let go = match (dirty, answer) {
        (false, _) => true,
        (true, Some(Answer::Discard)) => true,
        (true, Some(Answer::Save)) => saved,
        (true, Some(Answer::Cancel) | None) => false,
    };
    go.then_some(pending)
}

/// `pending` once the list has changed from `before` to `after` (a save sorts a new preset into
/// place): a Select points at the same preset by name, or is dropped (None) if it's gone.
pub fn retarget(pending: Pending, before: &[Preset], after: &[Preset]) -> Option<Pending> {
    match pending {
        Pending::Select(index) => {
            let name = &before.get(index)?.name;
            after.iter().position(|p| p.name == *name).map(Pending::Select)
        }
        other => Some(other),
    }
}
