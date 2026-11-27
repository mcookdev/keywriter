# Keyword Presets Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Replace the two-folder "label set" files with one list of keyword presets managed in
a Manage Presets window: built-ins locked, the user's own created, duplicated, edited, renamed
and deleted in the app.

**Architecture:** A new dependency-free module `klassifier/src/presets.rs` (in the lib, and
compiled into `klassifier-ui` by `#[path]` like `ui_model.rs`) owns listing, naming, validation
and file operations, all unit-tested on Linux. A new Slint window `PresetsWindow`
(`klassifier/ui/presets.slint`) driven from `klassifier/src/bin/klassifier-ui/presets_window.rs`
is opened from the Classify Photos dialog. The options protocol gains `LABELSET` on Cancel and
a `PRESETSWINDOW` geometry line, which `Options.lua` saves.

**Tech Stack:** Rust 1.99, Slint 1.18 (winit, femtovg + software renderer, `fluent-dark`
style), Lightroom Classic Lua 5.1.

**Spec:** `docs/superpowers/specs/2026-11-27-keyword-presets-design.md`

## Global Constraints

- Before every `make deploy`: `make bump PART=minor` (new behaviour in every pass). Never work
  around `tools/check-version.sh`.
- `make test` must pass (cargo fmt, clippy `-D warnings`, tests on Linux without `ui`), and
  `make clippy` (the Windows build, UI included) before each deploy.
- Commit straight to main; commit messages start `<version> build <n>: ` once bumped, as in
  `git log`.
- Built-in folder (`SETDIR builtin`) is never written. User presets are `<name>.txt` in
  `SETDIR user`.
- Names unique across built-in and user presets, ignoring case.
- Order everywhere: built-ins first (General first, then by name ignoring case), then user
  presets by name ignoring case.
- Legacy clash rename: `<Name> (mine).txt`, then `<Name> (mine 2).txt`, ...
- Copy: "Label set" becomes "keyword preset" in UI and README. Internal names (`LABELSET`,
  `LABELFILE`, `SETDIR`, `label-sets/`, `Klassifier Label Sets`, `prefs.labelSet`) stay.
- Colors: background `#262626`, controls `#2d2d2d`, borders `#4a4a4a`, text `#e6e6e6`,
  warnings `#e8b85a`, 12px text. Icons are Slint `Path`s, never emoji.
- Monospace editor font: `Consolas` on Windows, `Menlo` on macOS (set from Rust).
- Manage Presets: resizable, default 720 x 480 logical px, minimum 560 x 360, geometry saved
  as `presetsWindow` in the plugin prefs.

## Review Focus

1. **The user folder can't be written** (missing parent, read-only, a file where the folder
   should be): Duplicate / Save / Rename / Delete show the error in the window and change
   nothing; the editor keeps its text. Pinned by `file_ops_fail_cleanly` (Task 4) and
   `save_failure_keeps_the_old_file` (Task 7).
2. **Files with a BOM or CRLF line endings** (made in Notepad): the editor shows them cleanly,
   line numbers in problems are right, and Save writes plain `\n`. Pinned by
   `preset_text_reads_bom_and_crlf` and `problem_line_numbers_count_comments_and_blanks`
   (Task 6).
3. **Legacy clash when `<Name> (mine).txt` already exists**, or the rename fails: next free
   `(mine N)`; a failed rename is reported on stderr and the user file is left out, not
   overwriting anything. Pinned by `legacy_clash_takes_the_next_mine_name` (Task 1).
4. **Unsaved edits and every way out** (selecting another preset, +, ⧉, Done, Escape, the
   window's close button, closing Classify Photos while Manage is open): always asked, never
   lost. Pinned by `pending_actions_wait_for_unsaved_answer` (Task 8) and the manual checklist
   in Task 9.
5. **A long preset** (General x 5, ~600 lines, pasted at once): typing stays responsive because
   validation is a linear scan per change. Pinned by `checks_a_long_preset_quickly` (Task 6)
   and the manual checklist in Task 9.

---

## Pass 0: Slint spike (throwaway, not committed)

### Task 0: Prove the window mechanics on Windows

Unproven assumptions, each with its fallback. Work in the tree, run on Windows, record
results in this plan under "Spike results", then `git checkout -- . && git clean -fd klassifier`
(keep the plan edit).

**Files (temporary):** `klassifier/ui/spike.slint`, a `--spike` branch in
`klassifier/src/bin/klassifier-ui/main.rs`, exported from `klassifier/ui/main.slint`.

- [ ] **Step 1:** Build a `SpikeWindow` (resizable, 720 x 480) with: a left column of 7 rows
  each with a lock `Path` (a 10 x 12 padlock: rounded body + shackle arc), a `TextEdit` holding
  `General.txt` x 5 (~600 lines) with `font-family` bound to an `in property <string>
  mono-font`, a `read-only` toggle, and a `PopupWindow` with Save / Discard / Cancel opened by a
  `public function ask()` called from Rust.
- [ ] **Step 2:** `--spike` opens the existing `OptionsWindow` (with a fake `OptionsInput`), and
  a button-less 2 s timer then shows `SpikeWindow` and sets an `in property <bool> blocked` on
  `OptionsWindow` that shows a full-window `TouchArea` overlay (`#00000055`) and makes its
  `FocusScope` accept Escape/Return without acting. `OptionsWindow::on_close_requested` returns
  `KeepWindowShown` while blocked.
- [ ] **Step 3:** Run `make build && klassifier/target/x86_64-pc-windows-gnu/release/klassifier-ui.exe --spike`
  and check, writing each answer under "Spike results":
  1. Two windows show; hiding `SpikeWindow` returns to the options window and `run()` keeps
     going. *Fallback:* swap `OptionsWindow` contents for the manager (one window, resized).
  2. The overlay blocks clicks, Escape and the close button on the options window.
     *Fallback:* `options.hide()` while Manage is open, `show()` after.
  3. Typing in the 600-line `TextEdit` has no visible lag; `read-only: true` greys nothing by
     itself (note how to grey it: `color` on a wrapping `Rectangle`/`TextEdit` text color).
     *Fallback for greying:* show built-ins in a read-only `TextEdit` inside a `Rectangle` with
     `opacity: 0.7`.
  4. `Consolas` renders; the lock `Path` renders crisply at 1x and 1.5x scale.
  5. The `PopupWindow` shows centred in `SpikeWindow` and blocks the window behind it.
     *Fallback:* an inline confirm bar replacing the footer ("Delete Backstage? [Delete]
     [Cancel]").
  6. Ctrl+S reaches a `FocusScope` wrapping the `TextEdit` as `event.modifiers.control &&
     event.text == "s"` while the `TextEdit` has focus. *Fallback:* no shortcut.
- [ ] **Step 4:** Discard the spike code (`git checkout -- klassifier && git clean -fd klassifier`),
  commit only the "Spike results" section of this plan:
  `git commit -am "Keyword presets plan: spike results"`.

**Spike results** (Windows, 2026-11-27, checked by the user):
1. Two windows work; hiding the second returns to the options window, `run()` continues. No fallback needed.
2. The overlay (`#00000055` + `TouchArea`) blocks clicks, Escape and close. But the Hints
   `LineEdit` keeps focus and its caret blinks under the scrim: move focus to `keys`
   (the FocusScope) when `blocked` turns on, back to `hints-edit` when it turns off.
3. Typing in a 600-line `TextEdit` is smooth. Read-only: `read-only: true` plus `opacity: 0.7`
   on a wrapping `Rectangle` (not objected to).
4. `Consolas` and the lock `Path` (`M 2.5 5.5 L 2.5 3.5 A 2.5 2.5 0 0 1 7.5 3.5 L 7.5 5.5 M 1 5.5 L 9 5.5 L 9 11 L 1 11 Z`,
   10 x 12, stroke `#c8c8c8` 1.1px) render well.
5. `PopupWindow` works and blocks the window, but looked off-centre (~20 px right) and the
   user disliked right-aligned buttons: give popups an explicit `width` and `height`, centre
   with `(root.width - <w>) / 2`, and centre the buttons (`alignment: center`).
6. Ctrl+S reaches a FocusScope around the `TextEdit` as `event.modifiers.control && (event.text == "s" || event.text == "S")`.

---

## Pass 1: One preset list (no new window)

Deliverable: the Classify Photos menu lists built-ins then user presets, legacy clashes appear
as "General (mine)" and stay selected, Cancel keeps the remembered preset, wording says
"Keyword preset". The folder button stays for now.

### Task 1: `presets.rs` listing

**Files:**
- Create: `klassifier/src/presets.rs`
- Modify: `klassifier/src/lib.rs` (add `pub mod presets;`)
- Modify: `klassifier/src/ui_model.rs:546-590` (remove `DEFAULT_LABEL_SET`, `LabelSetEntry`,
  `list_label_sets`; update the `//!` protocol comment at lines 72-81)
- Modify: `klassifier/src/bin/klassifier-ui/main.rs` (add `#[path = "../../presets.rs"] mod presets;`
  next to `ui_model`; `show_options` uses `presets::list_presets`)
- Create: `klassifier/tests/presets.rs`; Modify: `klassifier/tests/ui_model.rs` (remove
  `lists_label_sets_from_both_folders`)

**Interfaces:**
- Produces:
  ```rust
  pub const DEFAULT_PRESET: &str = "General";
  #[derive(Debug, Clone, PartialEq)]
  pub struct Preset { pub name: String, pub path: PathBuf, pub builtin: bool }
  #[derive(Debug, Default, PartialEq)]
  pub struct Listing { pub presets: Vec<Preset>, pub renamed: Vec<(String, String)> }
  /// Lists both folders; renames legacy clashes on disk first (old -> new names in `renamed`).
  pub fn list_presets(builtin_dir: &Path, user_dir: &Path) -> Listing
  ```
  `presets.rs` uses only `std` (no anyhow, no crate deps).

- [ ] **Step 1: Write the failing tests** in `klassifier/tests/presets.rs` (helper
  `write_files(dir, names)` as in `tests/ui_model.rs`, contents `"label\n"`):
  ```rust
  #[test] fn lists_builtins_then_user_presets() {
      // builtin: Nature, General, city.TXT, notes.md, folder.txt/ (a dir); user: Birds, apple
      assert_eq!(names(&l.presets), ["General", "city", "Nature", "apple", "Birds"]);
      assert!(l.presets[..3].iter().all(|p| p.builtin) && l.presets[3..].iter().all(|p| !p.builtin));
      assert_eq!(l.presets[0].path, builtin.join("General.txt"));
      assert!(l.renamed.is_empty());
  }
  #[test] fn legacy_clash_is_renamed_to_mine() {
      // builtin General; user general.txt containing "mine\n"
      assert_eq!(names(&l.presets), ["General", "general (mine)"]);
      assert_eq!(l.renamed, [("general".to_string(), "general (mine)".to_string())]);
      assert_eq!(fs::read_to_string(user.join("general (mine).txt")).unwrap(), "mine\n");
      assert!(!user.join("general.txt").exists());
      assert_eq!(list_presets(&builtin, &user).renamed, []); // idempotent
  }
  #[test] fn legacy_clash_takes_the_next_mine_name() {
      // builtin General; user General.txt and "General (mine).txt"
      assert_eq!(names(&l.presets), ["General", "General (mine)", "General (mine 2)"]);
  }
  #[test] fn missing_folders_list_nothing() { /* both missing -> empty presets, no renames */ }
  ```
- [ ] **Step 2:** `cd klassifier && cargo test --target x86_64-unknown-linux-gnu --no-default-features --test presets`
  — expected: FAIL (`presets` not found).
- [ ] **Step 3:** Implement `list_presets` in `presets.rs`. Reading rules as today's
  `list_label_sets` (files only, `.txt` any case, non-empty stem, sorted by path before
  merging). Clash detection ignores case against built-in names; the new name is the first of
  `"{stem} (mine)"`, `"{stem} (mine 2)"`, ... not taken by any built-in or user name (ignoring
  case); rename with `fs::rename`; on error `eprintln!("cannot rename {}: {e}", ...)` and leave
  that file out. Sort key: `(!builtin, !name.eq_ignore_ascii_case(DEFAULT_PRESET), name.to_lowercase())`.
- [ ] **Step 4:** Switch `show_options` to `presets::list_presets(...).presets` (keep
  `renamed` for Task 2), delete the old listing code and its test, fix imports.
- [ ] **Step 5:** `make test` — expected: PASS.
- [ ] **Step 6:** Commit: `git add -A klassifier && git commit -m "Presets: one list, built-ins first, legacy clashes renamed (mine)"`.

### Task 2: Remembered preset follows renames, also on Cancel

**Files:**
- Modify: `klassifier/src/presets.rs`, `klassifier/src/ui_model.rs:615-640`
  (`write_options_result`), `klassifier/src/bin/klassifier-ui/main.rs` (`show_options`),
  `Klassifier.lrplugin/Options.lua:91-117`
- Test: `klassifier/tests/presets.rs`, `klassifier/tests/ui_model.rs`

**Interfaces:**
- Consumes: `Preset`, `Listing` (Task 1).
- Produces:
  ```rust
  /// `remembered` after applying `renamed` in order (exact names), if that preset still exists.
  pub fn current_name(remembered: Option<&str>, renamed: &[(String, String)], presets: &[Preset]) -> Option<String>
  // ui_model.rs — new `remembered` argument, written as LABELSET on Cancel (empty if None):
  pub fn write_options_result(out: &mut impl Write, outcome: Outcome, choice: Option<&OptionsChoice>,
      remembered: Option<&str>, window: Option<Geometry>) -> io::Result<()>
  ```

- [ ] **Step 1: Write the failing tests:**
  ```rust
  // tests/presets.rs
  #[test] fn current_name_follows_renames() {
      let presets = /* General (builtin), "General (mine)", "Beach" */;
      let r = vec![("General".into(), "General (mine)".into())];
      assert_eq!(current_name(Some("General"), &r, &presets).as_deref(), Some("General (mine)"));
      assert_eq!(current_name(Some("Beach"), &r, &presets).as_deref(), Some("Beach"));
      assert_eq!(current_name(Some("Gone"), &r, &presets), None);
      assert_eq!(current_name(None, &r, &presets), None);
      let chain = vec![("a".into(), "b".into()), ("b".into(), "Beach".into())];
      assert_eq!(current_name(Some("a"), &chain, &presets).as_deref(), Some("Beach"));
  }
  // tests/ui_model.rs
  #[test] fn cancel_writes_the_remembered_preset() {
      // Cancel, None choice, remembered Some("General (mine)") -> output contains
      // "RESULT\tcancel\n" and "LABELSET\tGeneral (mine)\n"; remembered None -> "LABELSET\t\n".
      // Ok with a choice writes LABELSET from the choice, not `remembered`.
  }
  ```
  Update existing `write_options_result` callers in tests to pass `None`.
- [ ] **Step 2:** `make test` — expected: FAIL (wrong arity / missing function).
- [ ] **Step 3:** Implement both. In `show_options`, the first selection is
  `current_name(input.label_set, &listing.renamed, &listing.presets)`, falling back to index 0;
  keep `renamed` in an `Rc<RefCell<Vec<(String, String)>>>` (Pass 2 appends to it) and
  recompute the remembered name from it when writing the result.
- [ ] **Step 4:** In `Options.lua`, after parsing and before `if result ~= 'ok'`:
  ```lua
  if result == 'cancel' and chosen.labelSet ~= nil then
  	prefs.labelSet = chosen.labelSet ~= '' and chosen.labelSet or nil
  end
  ```
  (`Exec.splitTabs` gives `''` for an empty field; check it does, else treat `nil` as empty.)
- [ ] **Step 5:** `make test` — expected: PASS. Commit:
  `git commit -am "Presets: remembered preset follows renames and survives Cancel"`.

### Task 3: Wording, README, deploy Pass 1

**Files:**
- Modify: `klassifier/ui/options.slint` ("Label set:" -> "Keyword preset:"; checkbox
  "Use only the hints, not the keyword preset"; folder button accessible label
  "Open your keyword presets folder"; comments)
- Modify: `klassifier/src/ui_model.rs:598-612` (`options_problem` copy), `klassifier/tests/ui_model.rs:414-425`
- Modify: `Klassifier.lrplugin/Klassifier.lua:106-107` (`' preset'` / `' preset + hints ('`),
  `Options.lua` comments
- Modify: `README.md` "Labels, label sets and hints" section (order, "(mine)" renames, wording)

- [ ] **Step 1:** Update the test's expected copy to
  `"No keyword presets: add a .txt file to your presets folder (the folder button)."` and the
  hint error's tail to `"Put mappings in a keyword preset instead."`; same text in
  `Options.lua:131`. Run `make test` — expected: FAIL, then change `options_problem` — PASS.
- [ ] **Step 2:** Apply the Slint, Lua and README wording changes listed above.
- [ ] **Step 3:** `make bump PART=minor && make test && make deploy` — expected: deploy OK.
- [ ] **Step 4: Manual check in Lightroom** (Windows): put a `General.txt` in the user folder;
  open Classify Photos: menu shows built-ins then "General (mine)", which is selected if
  General was remembered; Cancel, reopen: still "General (mine)"; labels say "Keyword preset".
- [ ] **Step 5:** Commit: `git commit -am "<version> build <n>: one keyword preset list, built-ins first"`.

---

## Pass 2a: Manage Presets window (browse, duplicate, delete)

Deliverable: a button next to the menu opens Manage Presets; built-ins show locked; any preset
can be duplicated; user presets can be deleted; the menu follows the manager's selection. No
editing yet (the folder button stays until Pass 2b).

### Task 4: Duplicate and delete in `presets.rs`

**Files:** Modify `klassifier/src/presets.rs`; Test `klassifier/tests/presets.rs`

**Interfaces:**
- Consumes: `Preset` (Task 1).
- Produces:
  ```rust
  /// `base`, else "base 2", "base 3", ... : the first not used by `presets`, ignoring case.
  pub fn free_name(base: &str, presets: &[Preset]) -> String
  /// Copies `source` to "<name> copy" (free_name) in `user_dir`, creating the folder; never overwrites.
  pub fn duplicate_preset(source: &Preset, user_dir: &Path, presets: &[Preset]) -> io::Result<Preset>
  /// Deletes a user preset's file; a built-in gives ErrorKind::PermissionDenied.
  pub fn delete_preset(preset: &Preset) -> io::Result<()>
  ```

- [ ] **Step 1: Write the failing tests:**
  ```rust
  #[test] fn free_names_count_up_ignoring_case() {
      // presets: "Untitled", "untitled 2"
      assert_eq!(free_name("Untitled", &p), "Untitled 3");
      assert_eq!(free_name("Beach", &p), "Beach");
  }
  #[test] fn duplicates_into_the_user_folder() {
      // builtin General ("a\nb\n"); user folder missing
      let copy = duplicate_preset(&general, &user, &listing).unwrap();
      assert_eq!((copy.name.as_str(), copy.builtin), ("General copy", false));
      assert_eq!(fs::read_to_string(user.join("General copy.txt")).unwrap(), "a\nb\n");
      let again = duplicate_preset(&general, &user, &list_presets(&builtin, &user).presets).unwrap();
      assert_eq!(again.name, "General copy 2");
  }
  #[test] fn deletes_only_user_presets() {
      assert_eq!(delete_preset(&general).unwrap_err().kind(), io::ErrorKind::PermissionDenied);
      assert!(builtin.join("General.txt").exists());
      delete_preset(&mine).unwrap(); assert!(!mine.path.exists());
  }
  #[test] fn file_ops_fail_cleanly() {
      // user_dir is a regular file: duplicate_preset is Err, nothing created
  }
  ```
- [ ] **Step 2:** `make test` — expected: FAIL. **Step 3:** implement (create with
  `OpenOptions::new().write(true).create_new(true)`). **Step 4:** `make test` — PASS.
- [ ] **Step 5:** Commit: `git commit -am "Presets: duplicate and delete"`.

### Task 5: The window, its protocol line and the Classify Photos button

**Files:**
- Create: `klassifier/ui/presets.slint` (`PresetRow`, `PresetsWindow`), export from
  `klassifier/ui/main.slint`
- Create: `klassifier/src/bin/klassifier-ui/presets_window.rs`
- Modify: `klassifier/ui/options.slint` (manage button, `blocked` overlay),
  `klassifier/src/bin/klassifier-ui/main.rs` (`--manage`, `show_options`),
  `klassifier/src/bin/klassifier-ui/win.rs` (`Fit::Sized`)
- Modify: `klassifier/src/ui_model.rs` (`PRESETSWINDOW` in `parse_options` /
  `write_options_result`, protocol comment), `klassifier/tests/ui_model.rs`
- Modify: `Klassifier.lrplugin/Exec.lua:106-122`, `Klassifier.lrplugin/Options.lua`

**Interfaces:**
- Consumes: `list_presets`, `duplicate_preset`, `delete_preset`, `current_name` (Tasks 1, 2, 4).
- Produces:
  ```rust
  // ui_model.rs
  pub struct OptionsInput { /* ... */ pub presets_window: Option<Geometry> }
  pub fn write_options_result(out, outcome, choice, remembered, window: Option<Geometry>,
      presets_window: Option<Geometry>) -> io::Result<()>   // writes "PRESETSWINDOW\t..." like WINDOW
  // win.rs
  pub enum Fit { Large, Fixed(f32, f32), /// Resizable: this size over Lightroom, or as left (at least `min`).
      Sized { size: (f32, f32), min: (f32, f32) } }
  // presets_window.rs
  pub struct ManageClosed { pub selected: Option<String>, pub renamed: Vec<(String, String)>, pub window: Option<Geometry> }
  pub struct ManageInput { pub builtin_dir: PathBuf, pub user_dir: PathBuf, pub select: Option<String>,
      pub window: Option<Geometry> }
  /// Shows Manage Presets; `on_close` runs once when it is closed (Done, Escape, close button).
  pub fn open(input: ManageInput, on_close: impl FnOnce(ManageClosed) + 'static) -> Result<PresetsWindow>
  pub const MONO_FONT: &str = if cfg!(target_os = "macos") { "Menlo" } else { "Consolas" };
  ```
  Slint:
  ```slint
  export struct PresetRow { name: string, builtin: bool, dirty: bool }
  export component PresetsWindow inherits Window {
      in property <[PresetRow]> presets;  in-out property <int> selected;
      in property <string> text;          in property <string> mono-font;
      in property <string> error;         // last failed file operation, "" when none
      callback select(int); callback duplicate(); callback delete(); callback done();
      public function confirm-delete() { /* opens the Delete <name>? popup */ }
  }
  // OptionsWindow additions: in property <bool> blocked; callback manage();
  ```
  Lua: `Exec.addSavedWindow(lines, key, tag)` / `Exec.saveWindow(output, key, tag)` with
  `tag` defaulting to `'WINDOW'`.

- [ ] **Step 1: Write the failing protocol tests** in `tests/ui_model.rs`:
  `parses_presets_window` (`PRESETSWINDOW\t10\t20\t720\t480\t0` -> `Rect { x: 10, y: 20, w: 720, h: 480 }`;
  a bad line -> `None`, not an error) and `writes_presets_window` (both `WINDOW` and
  `PRESETSWINDOW` lines present when given). `make test` — FAIL; implement in `ui_model.rs`
  (generalise `write_window(out, tag, window)`) — PASS.
- [ ] **Step 2:** `presets.slint` per the mockup in the spec: list 190 px wide on the left
  (rows: lock `Path` for built-ins, name, `•` when `dirty`); under it the ⧉ and − icon buttons
  (26 x 24, styled like `FolderButton`; − disabled when the selected row is built-in); right:
  header (lock + name + "built-in · duplicate it to make changes" in `#9a9a9a` for built-ins,
  just the name otherwise), a `read-only` `TextEdit` with `font-family: root.mono-font`
  (greyed per spike result 3); footer: `error` text in `#e8b85a` on the left, Done (primary)
  on the right. Escape = `done()`. Delete popup: "Delete <name>?" with Cancel / Delete.
- [ ] **Step 3:** `presets_window.rs::open`: lists presets, selects `input.select` (else 0),
  loads the selected file into `text` (`fs::read_to_string`, BOM stripped, `\r\n` -> `\n`; a
  read error shows in `error`); `duplicate` -> `duplicate_preset`, relist, select the copy;
  `delete` -> `confirm-delete()`, on confirm `delete_preset`, relist, select the neighbour
  (same index, clamped); errors go to `error`. Placed with
  `win::place(&ui, input.window, Fit::Sized { size: (720.0, 480.0), min: (560.0, 360.0) })`.
  `on_close_requested` -> close flow, `HideWindow`.
- [ ] **Step 4:** Options integration in `main.rs`: a `ManageButton` (same style as
  `FolderButton`, a three-lines-with-dots "list" `Path`, accessible label
  "Manage keyword presets") right of the menu, before the folder button. `manage` sets
  `blocked`, opens the window with `select` = the menu's current name; `on_close` clears
  `blocked`, appends `renamed`, refreshes the menu selecting `selected`, stores the geometry
  for `PRESETSWINDOW`. While `blocked`: overlay as proven in the spike, keys ignored,
  close request -> `KeepWindowShown`.
- [ ] **Step 5:** `--manage` flag (with `--options`): open Manage Presets at start; with
  `--screenshot`, render the presets window instead of the options dialog. Add it to `USAGE`.
- [ ] **Step 6:** Lua: `Options.lua` adds `Exec.addSavedWindow(input, 'presetsWindow', 'PRESETSWINDOW')`
  and `Exec.saveWindow(output, 'presetsWindow', 'PRESETSWINDOW')`.
- [ ] **Step 7:** `make test && make clippy` — PASS. Screenshot check:
  `klassifier-ui.exe --options --in <sample> --manage --screenshot shot.png` (sample = the
  `OPTIONS` text from `tests/ui_model.rs` with real folders) shows the mockup layout.
- [ ] **Step 8:** `make bump PART=minor && make deploy`. **Manual check:** open Manage from
  Classify Photos; options window ignores clicks/Escape/close while it's open; duplicate
  General -> "General copy" selected, back in Classify the menu shows it selected; delete it
  (asks first); − disabled on built-ins; move/resize the window, reopen: same place.
- [ ] **Step 9:** Commit: `git add -A && git commit -m "<version> build <n>: Manage Presets window: browse, duplicate, delete"`.

---

## Pass 2b: Editing

Deliverable: new, rename, edit, save and revert user presets in the app; unsaved changes are
always asked about; the folder button is gone.

### Task 6: Shared label-text rules

**Files:** Modify `klassifier/src/presets.rs`, `klassifier/src/siglip.rs:240-292`;
Test `klassifier/tests/presets.rs` (siglip's own tests must still pass unchanged)

**Interfaces:**
- Produces:
  ```rust
  /// "bird => Wildlife > Bird" -> ("bird", Some(["Wildlife", "Bird"])). Errors are today's texts.
  pub fn parse_label_line(line: &str) -> Result<(&str, Option<Vec<String>>), String>
  /// The first problem as "Line N: <error>", "Add at least one keyword, one per line." when
  /// there are no labels, or None.
  pub fn check_preset_text(text: &str) -> Option<String>
  /// The file's text for the editor: BOM removed, "\r\n" -> "\n".
  pub fn read_preset_text(path: &Path) -> io::Result<String>
  ```
  `siglip::read_labels` calls `crate::presets::parse_label_line` and wraps the `String` with
  `anyhow!` so its messages are unchanged.

- [ ] **Step 1: Write the failing tests:**
  ```rust
  #[test] fn problem_line_numbers_count_comments_and_blanks() {
      assert_eq!(check_preset_text("# c\n\ndog\nbird =>\n").as_deref(),
          Some("Line 4: empty keyword name after \"=>\" in \"bird =>\" (expected e.g. \"Wildlife > Bird\")"));
      assert_eq!(check_preset_text("=> Wildlife").as_deref(),
          Some("Line 1: no label before \"=>\" in \"=> Wildlife\""));
      assert_eq!(check_preset_text("dog\nBird => Wildlife > Bird\n"), None);
  }
  #[test] fn no_labels_is_a_problem() {
      for t in ["", "\n\n", "# only a comment\n"] {
          assert_eq!(check_preset_text(t).as_deref(), Some("Add at least one keyword, one per line."));
      }
  }
  #[test] fn preset_text_reads_bom_and_crlf() {
      // file bytes "\u{feff}dog\r\ncat\r\n" -> "dog\ncat\n"; check_preset_text of "dog\r\nbird =>" says "Line 2"
  }
  #[test] fn checks_a_long_preset_quickly() {
      let text = "dog\nBird => Wildlife > Bird\n".repeat(5000);
      let t = std::time::Instant::now(); assert_eq!(check_preset_text(&text), None);
      assert!(t.elapsed() < std::time::Duration::from_millis(50));
  }
  ```
- [ ] **Step 2:** `make test` — FAIL. **Step 3:** move `parse_label_line` to `presets.rs`,
  add the two functions (`check_preset_text` trims lines and skips `#` / blank exactly like
  `read_labels`). **Step 4:** `make test` — PASS (including
  `bad_keyword_mappings_are_errors_with_the_line` in siglip).
- [ ] **Step 5:** Commit: `git commit -am "Presets: label-text rules shared by the editor and the classifier"`.

### Task 7: Names, save and rename

**Files:** Modify `klassifier/src/presets.rs`; Test `klassifier/tests/presets.rs`

**Interfaces:**
- Produces:
  ```rust
  /// Why `name` can't be used, or None. `current`: the preset being renamed (may match itself).
  pub fn name_problem(name: &str, presets: &[Preset], current: Option<&str>) -> Option<String>
  /// Writes `text` (as "\n" lines, ending in "\n") to "<user_dir>/<name>.txt" via a temp file
  /// ".<name>.saving" in the same folder and a rename over; creates the folder.
  pub fn save_preset(user_dir: &Path, name: &str, text: &str) -> io::Result<PathBuf>
  /// Renames a user preset's file; a case-only change goes through ".<new>.renaming".
  /// Built-in -> PermissionDenied; an existing other file -> AlreadyExists.
  pub fn rename_preset(preset: &Preset, new_name: &str) -> io::Result<Preset>
  ```
  `name_problem` messages (exact copy):
  - empty after trim: `"Enter a name."`
  - leading/trailing space or `.`: `"A name can't start or end with a space or a dot."`
  - any of `/ \ : * ? " < > |` or a control char: `"A name can't contain / \\ : * ? \" < > | or control characters."`
  - Windows reserved (`CON PRN AUX NUL COM1-9 LPT1-9`, ignoring case and any extension):
    `"\"{name}\" is a reserved name on Windows."`
  - over 100 chars: `"Keep the name to 100 characters or fewer."`
  - another preset, ignoring case: `"There's already a preset called \"{other}\"."`

- [ ] **Step 1: Write the failing tests:** `name_rules` (one assert per message above, plus
  `name_problem("backstage", &p, Some("Backstage")) == None` and
  `name_problem("general", &p, Some("Beach"))` -> the clash message with `"General"`);
  `saves_atomically_and_lists_the_result` (save twice, content replaced, no `.saving` left,
  `list_presets` shows it); `save_failure_keeps_the_old_file` (make `.<name>.saving` a
  directory so the temp write fails: Err, old content intact);
  `renames_including_case_only` (`Beach` -> `beach`: `read_dir` shows `beach.txt`, not
  `Beach.txt`; `Beach` -> `Shore`; onto an existing `Other` -> `AlreadyExists`; built-in ->
  `PermissionDenied`).
- [ ] **Step 2:** `make test` — FAIL. **Step 3:** implement. **Step 4:** `make test` — PASS.
- [ ] **Step 5:** Commit: `git commit -am "Presets: name rules, atomic save, rename"`.

### Task 8: Editing in the window

**Files:** Modify `klassifier/ui/presets.slint`, `klassifier/src/bin/klassifier-ui/presets_window.rs`;
Create the pending-action logic in `klassifier/src/presets.rs` so it's testable; Test
`klassifier/tests/presets.rs`

**Interfaces:**
- Consumes: Tasks 4, 6, 7.
- Produces:
  ```rust
  // presets.rs — what to do once the user has answered about unsaved changes.
  #[derive(Debug, Clone, Copy, PartialEq)]
  pub enum Pending { Select(usize), New, Duplicate, Close }
  #[derive(Debug, Clone, Copy, PartialEq)]
  pub enum Answer { Save, Discard, Cancel }
  /// The action to run now: Some(pending) when `dirty` is false or the answer lets it go ahead
  /// (Save only when `saved` succeeded), None to stay put.
  pub fn after_answer(pending: Pending, answer: Option<Answer>, dirty: bool, saved: bool) -> Option<Pending>
  ```
  Slint additions to `PresetsWindow`:
  ```slint
  in-out property <string> edit-text;  in property <string> original-text;
  out property <bool> dirty: edit-text != original-text;
  pure callback problem-with(string) -> string;   // check_preset_text
  pure callback name-problem(string) -> string;   // name_problem for the selected preset
  callback save(); callback revert(); callback new(); callback rename(string);
  callback unsaved-answer(int);                   // 0 Save, 1 Discard, 2 Cancel
  public function ask-unsaved() { /* Save (disabled while problem != "") / Discard / Cancel */ }
  public function start-rename() { /* header name becomes a LineEdit, focused, selected */ }
  ```

- [ ] **Step 1: Write the failing test** `pending_actions_wait_for_unsaved_answer`:
  ```rust
  assert_eq!(after_answer(Pending::Close, None, false, false), Some(Pending::Close));
  assert_eq!(after_answer(Pending::Select(2), None, true, false), None); // must ask first
  assert_eq!(after_answer(Pending::New, Some(Answer::Discard), true, false), Some(Pending::New));
  assert_eq!(after_answer(Pending::Close, Some(Answer::Save), true, false), None); // save failed
  assert_eq!(after_answer(Pending::Close, Some(Answer::Save), true, true), Some(Pending::Close));
  assert_eq!(after_answer(Pending::Duplicate, Some(Answer::Cancel), true, true), None);
  ```
  `make test` — FAIL; implement; PASS.
- [ ] **Step 2: Slint.** User presets get an editable `TextEdit` bound to `edit-text`; under it
  the problem line (`problem-with(edit-text)`, `#e8b85a`); footer Revert and Save (shown for
  user presets; enabled when `dirty`, Save also needs no problem); the + icon button first in
  the list toolbar; header name clickable for user presets -> `start-rename()`; the rename
  `LineEdit` shows `name-problem(text)` under it, Return commits only when it's "", Escape
  cancels. Ctrl+S = `save()` if spike result 6 allows. `•` on the dirty row.
- [ ] **Step 3: Rust wiring in `presets_window.rs`.** Every select/new/duplicate/close goes
  through `after_answer`; when it returns None and `dirty`, store the pending action and call
  `ask-unsaved()`, then resolve on `unsaved-answer`. New = a draft row
  `free_name("Untitled", ...)`, not on disk, empty text, `start-rename()`; Discard on a draft
  removes it. Save: draft -> `save_preset`; existing -> `save_preset` with its name; success sets
  `original-text`, relists, keeps the selection; failure -> `error`, text kept. Rename: draft ->
  just the name; saved -> `rename_preset`, push `(old, new)` to `renamed`. Revert sets
  `edit-text = original-text`.
- [ ] **Step 4:** `make test && make clippy` — PASS; screenshot with `--manage` on a user
  preset with an error shows the problem line and disabled Save.
- [ ] **Step 5:** Commit: `git commit -am "Manage Presets: new, rename, edit, save, revert"`.

### Task 9: Remove the folder button, README, deploy Pass 2b

**Files:** Modify `klassifier/ui/options.slint` (remove `FolderButton`, `open-folder`),
`klassifier/src/bin/klassifier-ui/main.rs` (remove `on_open_folder`),
`klassifier/src/bin/klassifier-ui/win.rs` (remove `open_folder` and its platform code if
unused), `klassifier/src/ui_model.rs` + test (`options_problem` copy), `README.md`

- [ ] **Step 1:** `options_problem` test copy ->
  `"No keyword presets: make one with Manage Presets (the button next to the menu)."`;
  `make test` FAIL -> change -> PASS.
- [ ] **Step 2:** Remove the folder button and `open_folder` (clippy finds leftovers).
- [ ] **Step 3:** README: rewrite "Labels, label sets and hints" as "Keyword presets and hints":
  Manage Presets (locked built-ins, duplicate to change one, new/rename/edit/delete your own,
  unsaved changes are asked about), where user presets live (still plain `.txt` files you can
  back up), the `(mine)` rename, the file format (unchanged, with the nested keyword section).
- [ ] **Step 4:** `make bump PART=minor && make test && make deploy`.
- [ ] **Step 5: Manual checklist in Lightroom:**
  - New -> type name -> paste 600 lines -> no lag; bad `=>` line shows "Line N: ..." and
    Save disabled; fix -> Save -> menu in Classify lists it.
  - Edit, then each of: other preset, +, ⧉, Done, Escape, window close button -> asked
    Save / Discard / Cancel; Cancel stays with the text intact.
  - Rename `backstage` -> `Backstage`: file on disk changes case; rename onto "general" refused.
  - Make the user folder read-only (Windows: folder Properties): Save shows an error, text kept.
  - Rename the remembered preset, Cancel Classify, reopen: still selected.
- [ ] **Step 6:** Commit: `git commit -am "<version> build <n>: edit keyword presets in the app; folder button removed"`.
