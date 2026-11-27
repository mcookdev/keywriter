# Keyword presets managed in the app

## Why

Today the keyword lists ("label sets") live as `.txt` files in two folders: the plugin's
`Klassifier.lrplugin/label-sets/` (replaced on every update) and the user's
`Klassifier Label Sets` folder in Lightroom's app data. A user file with a built-in's name
overrides it (`list_label_sets` in `klassifier/src/ui_model.rs`). Making or changing a set
means clicking the folder button in Classify Photos and editing files in a text editor;
changing a built-in means copying it into the user folder first.

The goal is to manage everything inside the app: one list of **keyword presets**, created,
edited, duplicated, renamed and deleted in a window of their own, with no files or folders in
sight.

## Goals

- One list of presets in the Classify Photos menu and in a new **Manage Presets** window.
- Built-in presets are locked: shown with a lock icon, read-only, never deleted, and always the
  plugin's current version (so they keep getting plugin updates).
- The user can create a preset, duplicate any preset (built-in or their own), and edit, rename
  and delete their own.
- Editing shows mistakes (e.g. a bad `=>` mapping) as they're typed, with the line number.

## Non-goals

- No per-preset "reset to factory" and no "restore built-in presets": built-ins can't be
  changed or deleted, so there is nothing to restore.
- No structured row-per-keyword editor; the editor is plain text in today's file format.
- No import/export, sharing, sync or reordering.
- No change to how hints work, to the label file format, or to the classifier.

## Anti-goals

- A cluttered window. The user asked for a clean interface; the mockup below is the bar.
- Losing a user's existing sets, comments or edits (no silent overwrites, no unsaved edits
  thrown away without asking).
- The editor accepting text the classifier then rejects, or the reverse.

## Approaches considered

Storage:

- **A. Built-ins as a read-only base layer, user presets as files in the user folder (chosen).**
  Built-ins are read straight from the plugin's `label-sets/`, so updates reach them.
- B. Copy the built-ins into the user folder once and treat that folder as the whole list.
  Simpler model, but the copies freeze at the version copied and never get plugin updates.
  Rejected for that reason.

Editing:

- **1. Plain text editor (chosen).** Same format as the files: one label per line, `#`
  comments, `label => Parent > Child` mappings. Paste-friendly, keeps comments, least UI work.
- 2. A row per keyword with a mapping column. Tidier, but drops comments, makes pasting long
  lists awkward, and is much more Slint work. Rejected.

Originally per-preset reset and a "restore built-in presets" link were planned; once built-ins
became locked (change one by duplicating it), both were dropped.

## Design

### Storage

- Built-in presets: the `.txt` files in `Klassifier.lrplugin/label-sets/` (the `SETDIR builtin`
  folder). Never written by the app.
- User presets: the `.txt` files in the user folder (`SETDIR user`, `Klassifier Label Sets` in
  Lightroom's app data). The file name without `.txt` is the preset name. Existing user files
  become user presets with no migration.
- Names are unique across both, ignoring case. A user preset can never take a built-in's name.
- **Legacy clash:** a user file whose name matches a built-in (today's override mechanism, e.g.
  a copy of `General.txt`) is renamed on disk to `<Name> (mine).txt` (if that's taken too,
  `<Name> (mine 2).txt`, and so on), so both appear. This happens when the presets are listed.
  `list_label_sets` stops doing the override. The same rename applies if a plugin update later
  ships a built-in whose name matches a user preset.
- **The remembered choice follows the rename** *(builder-check call)*: the rename step reports
  old -> new names, and `show_options` maps the incoming `LABELSET` through them before choosing
  the selection, so someone who classified with their own "General" keeps getting
  "General (mine)", not the built-in. The rename is silent; the "(mine)" name explains itself.
- The user folder is created when first needed (as today).

### Manage Presets window

A second window of `klassifier-ui`, opened from the Classify Photos dialog. Layout (the
approved mockup):

```
┌ Keyword Presets ──────────────────────────────────────────────┐
│ 🔒 General         │ 🔒 General  built-in · duplicate it to    │
│ 🔒 City and Street │             make changes                  │
│ 🔒 Cleanup         │ ┌───────────────────────────────────────┐ │
│ 🔒 Nature          │ │ # People                              │ │
│ 🔒 Wedding         │ │ Portrait                              │ │
│    Backstage •     │ │ Selfie        (read-only, greyed)     │ │
│    Roller Derby    │ │ …                                     │ │
│                    │ └───────────────────────────────────────┘ │
│ [+] [⧉] [−]        │ Line 5: empty keyword name after "=>" …   │
├────────────────────┴──────────────────────────────────────────┤
│                                  [Revert] [Save]  [Done]      │
└───────────────────────────────────────────────────────────────┘
```

- **List** (left), as in the mockup *(builder-check call)*: built-ins first (General first,
  then by name ignoring case), each with a lock icon, then the user's presets by name ignoring
  case. The Classify Photos menu uses the same order, so the two lists match. A `•` marks the
  selected preset when it has unsaved changes.
- **Window size** *(builder-check call)*: resizable, with the list a fixed width and the editor
  taking the rest; it opens at a sensible default (about 720 x 480) and remembers its size and
  position like the other windows. That adds a second window-geometry line to the options
  protocol (e.g. `PRESETSWINDOW`, input and output, same fields as `WINDOW`), which
  `Options.lua` passes and saves as `presetsWindow`. Readers ignore unknown lines, so this is
  backward-compatible; document it in the protocol comment in `ui_model.rs`.
- **Below the list:** small icon buttons **+** (New), **⧉** (Duplicate), **−** (Delete).
  Delete is disabled for built-ins.
- **Header** (right): the preset's name. For a built-in: lock + name + "built-in · duplicate it
  to make changes". For a user preset, clicking the name edits it in place (rename).
- **Editor:** a multi-line text box with the preset's file contents in a monospace font.
  Read-only and greyed for built-ins. Under it, the first problem in the text, if any, in the
  dialog's warning color (`#e8b85a`), e.g. `Line 5: empty keyword name after "=>"`.
- **Footer:** Revert and Save (user presets only; enabled when there are unsaved changes; Save
  also needs the text to be valid), and Done (closes the window).
- Dark theme matching the existing windows (`#262626` background, `#2d2d2d` controls,
  `#4a4a4a` borders, 12px text).

Behaviour:

- **New:** creates `Untitled` (`Untitled 2`, … if taken) with empty text, selects it, and puts
  the name in rename mode. It's marked unsaved (`•`) and only written on first Save (an empty
  preset has no labels, so it can't be saved as is). Discarding an unsaved new preset removes it
  from the list.
- **Duplicate:** copies the selected preset (built-in or user) to `<Name> copy`
  (`<Name> copy 2`, …), saved immediately, and selects it.
- **Delete:** asks "Delete <Name>?" and deletes the file. Selection moves to the neighbour.
- **Rename:** refused, with the reason shown, if the name is empty, matches another preset
  ignoring case, or can't be a file name on Windows or macOS (`/ \ : * ? " < > |`, control
  characters, leading/trailing spaces or dots, Windows reserved names like `CON`, `NUL`).
  Renaming renames the file. A case-only rename (`backstage` -> `Backstage`) is allowed: the
  name only clashes with itself, and both file systems are case-insensitive, so it needs a
  rename that really changes the case on disk (e.g. via a temporary name).
- **Save:** writes the text to the preset's file (write to a temp file in the same folder, then
  rename over, so a failed save leaves the old file intact). Disabled while the text has a
  problem or has no labels.
- **Unsaved changes:** selecting another preset, New, Duplicate, or Done/closing the window
  with unsaved changes asks Save / Discard / Cancel.
- **Validation** uses the same rules as the classifier's `read_labels` / `parse_label_line`
  (`klassifier/src/siglip.rs`), from one shared function, so the editor and the classifier
  always agree. "No labels" counts as a problem. `klassifier-ui` compiles `ui_model.rs` in by
  `#[path]` and doesn't link the library, so the label-line parser moves into a small
  dependency-free module that both `siglip.rs` and `klassifier-ui` include.
- **Modality:** Slint has no modal windows. While Manage Presets is open, the Classify Photos
  window ignores input (Escape, Return, clicks and its close button do nothing), so Escape in
  Manage Presets can't cancel the classification behind it. Escape in Manage Presets acts as
  Done.
- **Confirmations** (Delete, Save / Discard / Cancel) are in-window `PopupWindow`s, like the
  review window's "Discard your changes?" (`main.slint`). The Manage window is big enough that
  clipping to it isn't a problem.
- **Files changed outside the app** while the window is open: last write wins. The list is
  read when the window opens; that's enough for a single-user tool.

### Classify Photos dialog changes

- The label "Label set:" becomes "Keyword preset:".
- The folder button is replaced by a button that opens Manage Presets (same size and style;
  icon and accessible label "Manage keyword presets").
- When Manage Presets closes, the menu is listed again and selects the preset that was selected
  in Manage Presets. If the previously chosen preset was deleted, it falls back as today (by
  name, else General).
- **Renames reach the remembered choice even on Cancel.** `Options.lua` saves `prefs.labelSet`
  only on OK today, so a rename (legacy clash or in Manage Presets) followed by Cancel would
  leave the old name remembered, and next time it would silently fall back to the built-in or
  General. So the dialog writes the remembered preset's current name on every outcome
  (`LABELSET` on Cancel too: the remembered name after renames, or none if it was deleted),
  and `Options.lua` saves it whatever the result.
- The "No label sets" problem message now points at the manage button instead of the folder.
- The rest is unchanged: hints, "Use only the hints", the remembered choice, and the output
  protocol (`LABELSET` / `LABELFILE` lines, read by `Options.lua`), apart from the added
  `PRESETSWINDOW` line above.

### Wording

"Label set" becomes "keyword preset" in the UI and README. Internal names (`LABELSET`,
`list_label_sets`, `label-sets/`, `Klassifier Label Sets`, `Options.lua` prefs) stay as they
are, so remembered choices and existing folders keep working.

### Tests

In `klassifier/tests/ui_model.rs`, unit tests for: listing (both folders, order, no override),
legacy clash renaming, name validation (each refusal case), unique-name generation
(`Untitled 2`, `copy 2`), the shared label-text validator (matches `read_labels` errors and line
numbers), save/rename (including case-only)/delete on a temp folder, mapping the remembered
name through renames, and the options output on Cancel carrying `LABELSET`. The window itself
is checked with the
existing `--screenshot` mechanism.

## Constraints

- Keep `Info.lua` and `Cargo.toml` versions in sync and bump before every deploy
  (`make bump PART=minor` for this feature).
- Windows and macOS (Apple Silicon) are both supported; names and file handling must work on
  both (case-insensitive file systems on both by default).
- Slint UI: the existing native-menu approach for the dropdown stays (Slint popups clip to the
  window).
- Commit straight to main.

## Left to the builder

- Whether Manage Presets is a separate window or replaces the options window's contents while
  open, as long as it looks like the mockup. A separate window is the expectation.
- Line endings and BOM on save (`read_labels` accepts both; keep it consistent per platform).
- The exact icons (lock, manage button) and the confirmation dialogs' look, within the dark
  theme. Draw icons as Slint `Path`s like the folder button: the mockup's emoji won't render
  reliably with femtovg/software rendering.
- The editor's monospace font: name one per platform (`report.slint` uses `Consolas`, which
  macOS doesn't have; `Menlo` there).
- Keyboard shortcuts (e.g. Ctrl/Cmd+S to save) if cheap.
- Code structure: where the preset file operations live (likely `ui_model.rs` or a new module
  in the library, so they're testable).

## Revision 2 (2026-11-27, after the first Lightroom test)

The user asked for these changes after trying 3.5.x:

- **Autosave.** Edits save 750 ms after typing stops, and before leaving the preset (another
  preset, +, ⧉, Done, Esc, the close button). Save, Revert and Ctrl+S are gone. Validation
  stays: text with a problem isn't saved, and leaving it asks "Keep Editing / Discard
  Changes", saying why (`presets::leave_action`). A failed save asks the same way. A new
  preset left empty is dropped without asking.
- **Duplicate** starts renaming the copy, as New does.
- **Built-ins** show their text in a scroll-only view: no cursor, no selection.
- **Hiding built-ins:** each built-in has a "Show in menu" checkbox (per preset, the user's
  choice). Hidden built-ins stay in the manager, dimmed, and are left out of the Classify
  Photos menu. Names are kept in `.hidden-presets` in the user folder (not a `.txt`, so not a
  preset). A remembered preset that's now hidden falls back to the first one in the menu.
- **Name:** the window is the "Keyword Presets Manager".
- Renaming keeps the typed name when focus leaves the name box (the user's test showed that
  clicking away lost it) and before any action that leaves the preset.
