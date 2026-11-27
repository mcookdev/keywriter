//! Manage Presets: lists the keyword presets (`presets::list_presets`), shows the selected
//! one's text, and creates, duplicates, edits, renames and deletes the user's presets.
//! Unsaved changes are asked about before anything leaves them (`presets::after_answer`).
//! Opened from the Classify Photos dialog, which takes no input while it's open.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use anyhow::Result;
use slint::{CloseRequestResponse, ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::presets::{self, Answer, Pending, Preset};
use crate::ui_model::Geometry;
use crate::win::{self, Fit};
use crate::{PresetRow, PresetsWindow};

/// The editor's font: one each platform has.
pub const MONO_FONT: &str = if cfg!(target_os = "macos") { "Menlo" } else { "Consolas" };

pub struct ManageInput {
    pub builtin_dir: PathBuf,
    pub user_dir: PathBuf,
    /// The preset to select first (else the first one).
    pub select: Option<String>,
    /// Where the window was last closed.
    pub window: Option<Geometry>,
}

/// What Manage Presets ends with.
pub struct ManageClosed {
    /// The preset selected when it closed.
    pub selected: Option<String>,
    /// User presets renamed while it was open (old name, new name), in order.
    pub renamed: Vec<(String, String)>,
    pub window: Option<Geometry>,
}

struct State {
    builtin_dir: PathBuf,
    user_dir: PathBuf,
    /// As listed, plus a new unsaved preset at the end while `draft`.
    presets: Vec<Preset>,
    selected: usize,
    /// The selected preset is new and not on disk yet (always the last one).
    draft: bool,
    /// The selected preset's file couldn't be read, so it mustn't be saved over.
    locked: bool,
    /// Waiting for the answer to "Save your changes?".
    pending: Option<Pending>,
    renamed: Vec<(String, String)>,
    rows: Rc<VecModel<PresetRow>>,
    on_close: Option<Box<dyn FnOnce(ManageClosed)>>,
}

type Shared = Rc<RefCell<State>>;

fn set_rows(state: &State) {
    let rows = state.presets.iter().map(|p| PresetRow { name: p.name.as_str().into(), builtin: p.builtin });
    state.rows.set_vec(rows.collect::<Vec<_>>());
}

/// Shows `index` (clamped): its row selected, its saved text in the editor. A name being typed
/// for the previous selection is dropped.
fn show(ui: &PresetsWindow, state: &mut State, index: usize) {
    ui.invoke_cancel_rename();
    state.selected = index.min(state.presets.len().saturating_sub(1));
    ui.set_selected(state.selected as i32);
    ui.set_draft(state.draft);
    state.locked = false;
    let text = match state.presets.get(state.selected) {
        Some(_) if state.draft => String::new(),
        Some(preset) => presets::read_preset_text(&preset.path).unwrap_or_else(|e| {
            ui.set_error(format!("Can't read {} ({e}), so it's shown read-only.", preset.name).into());
            state.locked = true;
            String::new()
        }),
        None => String::new(),
    };
    ui.set_locked(state.locked);
    ui.set_original_text(text.as_str().into());
    ui.set_edit_text(text.into());
}

/// Lists the presets again (dropping any draft) and selects `select` (by name), else the same
/// row index. `reload`: show the selected preset's saved text; else keep the editor as it is.
fn relist(ui: &PresetsWindow, state: &mut State, select: Option<&str>, reload: bool) {
    let listing = presets::list_presets(&state.builtin_dir, &state.user_dir);
    state.renamed.extend(listing.renamed.iter().cloned());
    let select = presets::current_name(select, &listing.renamed, &listing.presets);
    state.presets = listing.presets;
    state.draft = false;
    set_rows(state);
    let index = select.and_then(|name| state.presets.iter().position(|p| p.name == name)).unwrap_or(state.selected);
    if reload {
        show(ui, state, index);
    } else {
        state.selected = index.min(state.presets.len().saturating_sub(1));
        ui.set_selected(state.selected as i32);
        ui.set_draft(false);
    }
}

/// Saves the editor's text as the selected user preset. True if it was saved.
fn save(ui: &PresetsWindow, state: &mut State) -> bool {
    let Some(preset) = state.presets.get(state.selected).cloned() else { return false };
    let text = ui.get_edit_text().to_string();
    if preset.builtin || state.locked || presets::check_preset_text(&text).is_some() {
        return false;
    }
    match presets::save_preset(&state.user_dir, &preset.name, &text, state.draft) {
        Ok(_) => {
            ui.set_error(SharedString::default());
            // The editor keeps its text (and cursor); it's now what's saved.
            ui.set_original_text(text.into());
            relist(ui, state, Some(&preset.name), false);
            true
        }
        Err(e) => {
            ui.set_error(format!("Can't save {}: {e}", preset.name).into());
            false
        }
    }
}

/// Drops the unsaved new preset, selecting the one before it.
fn drop_draft(ui: &PresetsWindow, state: &mut State) {
    if state.draft {
        state.presets.pop();
        state.draft = false;
        set_rows(state);
        show(ui, state, state.selected.saturating_sub(1));
    }
}

/// Hides the window and hands over what it ended with (once).
fn close(ui: &PresetsWindow, state: &Shared) {
    let window = win::geometry(ui.window());
    let _ = ui.hide();
    let mut state = state.borrow_mut();
    let closed = ManageClosed {
        selected: state.presets.get(state.selected).filter(|_| !state.draft).map(|p| p.name.clone()),
        renamed: std::mem::take(&mut state.renamed),
        window,
    };
    if let Some(on_close) = state.on_close.take() {
        drop(state);
        on_close(closed);
    }
}

/// Does `pending`, now that nothing unsaved is in the way.
fn run(ui: &PresetsWindow, shared: &Shared, pending: Pending) {
    if pending == Pending::Close {
        return close(ui, shared);
    }
    let mut state = shared.borrow_mut();
    ui.set_error(SharedString::default());
    match pending {
        Pending::Select(index) => show(ui, &mut state, index),
        Pending::New => {
            drop_draft(ui, &mut state);
            let name = presets::free_name("Untitled", &state.presets);
            let path = state.user_dir.join(format!("{name}.txt"));
            state.presets.push(Preset { name, path, builtin: false });
            state.draft = true;
            set_rows(&state);
            let last = state.presets.len() - 1;
            show(ui, &mut state, last);
            drop(state);
            ui.invoke_start_rename();
        }
        Pending::Duplicate => {
            let Some(source) = state.presets.get(state.selected).cloned() else { return };
            match presets::duplicate_preset(&source, &state.user_dir, &state.presets) {
                Ok(copy) => relist(ui, &mut state, Some(&copy.name), true),
                Err(e) => ui.set_error(format!("Can't duplicate {}: {e}", source.name).into()),
            }
        }
        Pending::Close => unreachable!(),
    }
}

/// Does `pending` at once, or first asks about unsaved changes.
fn request(ui: &PresetsWindow, shared: &Shared, pending: Pending) {
    match presets::after_answer(pending, None, ui.get_dirty(), false) {
        Some(pending) => run(ui, shared, pending),
        None => {
            shared.borrow_mut().pending = Some(pending);
            ui.invoke_ask_unsaved();
        }
    }
}

/// Makes the window, not yet placed or shown; `on_close` runs once when it closes.
pub fn build(input: ManageInput, on_close: impl FnOnce(ManageClosed) + 'static) -> Result<PresetsWindow> {
    let ui = PresetsWindow::new()?;
    ui.set_mono_font(MONO_FONT.into());
    let rows = Rc::new(VecModel::<PresetRow>::default());
    ui.set_presets(ModelRc::from(rows.clone() as Rc<dyn Model<Data = PresetRow>>));
    let shared: Shared = Rc::new(RefCell::new(State {
        builtin_dir: input.builtin_dir,
        user_dir: input.user_dir,
        presets: Vec::new(),
        selected: 0,
        draft: false,
        locked: false,
        pending: None,
        renamed: Vec::new(),
        rows,
        on_close: Some(Box::new(on_close)),
    }));
    relist(&ui, &mut shared.borrow_mut(), input.select.as_deref(), true);

    ui.on_problem_with(|text| presets::check_preset_text(&text).unwrap_or_default().into());
    let s = shared.clone();
    ui.on_name_problem(move |name| {
        let state = s.borrow();
        let current = state.presets.get(state.selected).map(|p| p.name.as_str());
        // The selected preset (saved or a draft) may keep its own name, in any case.
        presets::name_problem(&name, &state.presets, current).unwrap_or_default().into()
    });

    let (weak, s) = (ui.as_weak(), shared.clone());
    ui.on_select(move |index| {
        let Some(ui) = weak.upgrade() else { return };
        if index as usize != s.borrow().selected {
            request(&ui, &s, Pending::Select(index.max(0) as usize));
        }
    });
    let (weak, s) = (ui.as_weak(), shared.clone());
    ui.on_new(move || {
        if let Some(ui) = weak.upgrade() {
            request(&ui, &s, Pending::New);
        }
    });
    let (weak, s) = (ui.as_weak(), shared.clone());
    ui.on_duplicate(move || {
        if let Some(ui) = weak.upgrade() {
            request(&ui, &s, Pending::Duplicate);
        }
    });
    let (weak, s) = (ui.as_weak(), shared.clone());
    ui.on_delete(move || {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = s.borrow_mut();
        if state.draft {
            return drop_draft(&ui, &mut state);
        }
        let Some(preset) = state.presets.get(state.selected).cloned() else { return };
        match presets::delete_preset(&preset) {
            Ok(()) => {
                ui.set_error(SharedString::default());
                // The same row index: the preset that was below it.
                relist(&ui, &mut state, None, true);
            }
            Err(e) => ui.set_error(format!("Can't delete {}: {e}", preset.name).into()),
        }
    });
    let (weak, s) = (ui.as_weak(), shared.clone());
    ui.on_save(move || {
        if let Some(ui) = weak.upgrade() {
            // A new name still being typed is part of what's saved.
            ui.invoke_finish_rename();
            save(&ui, &mut s.borrow_mut());
        }
    });
    let weak = ui.as_weak();
    ui.on_revert(move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_edit_text(ui.get_original_text());
        }
    });
    let (weak, s) = (ui.as_weak(), shared.clone());
    ui.on_rename(move |name| {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = s.borrow_mut();
        let selected = state.selected;
        let Some(preset) = state.presets.get(selected).cloned() else { return };
        if state.draft {
            let path = state.user_dir.join(format!("{name}.txt"));
            state.presets[selected] = Preset { name: name.to_string(), path, builtin: false };
            set_rows(&state);
            return;
        }
        match presets::rename_preset(&preset, &name) {
            Ok(renamed) => {
                ui.set_error(SharedString::default());
                state.renamed.push((preset.name, renamed.name.clone()));
                // Unsaved edits stay in the editor.
                relist(&ui, &mut state, Some(&renamed.name), false);
            }
            Err(e) => ui.set_error(format!("Can't rename {}: {e}", preset.name).into()),
        }
    });
    let (weak, s) = (ui.as_weak(), shared.clone());
    ui.on_unsaved_answer(move |answer| {
        let Some(ui) = weak.upgrade() else { return };
        let answer = match answer {
            0 => Answer::Save,
            1 => Answer::Discard,
            _ => Answer::Cancel,
        };
        let Some(pending) = s.borrow_mut().pending.take() else { return };
        if answer == Answer::Save {
            ui.invoke_finish_rename();
        }
        let before = s.borrow().presets.clone();
        let saved = answer == Answer::Save && save(&ui, &mut s.borrow_mut());
        if answer == Answer::Discard {
            let mut state = s.borrow_mut();
            drop_draft(&ui, &mut state);
            ui.set_edit_text(ui.get_original_text());
        }
        // Saving or dropping a new preset reorders the list: select the preset that was clicked.
        let pending = presets::retarget(pending, &before, &s.borrow().presets);
        if let Some(pending) = pending.and_then(|p| presets::after_answer(p, Some(answer), true, saved)) {
            run(&ui, &s, pending);
        }
    });
    let (weak, s) = (ui.as_weak(), shared.clone());
    ui.on_done(move || {
        if let Some(ui) = weak.upgrade() {
            request(&ui, &s, Pending::Close);
        }
    });
    let (weak, s) = (ui.as_weak(), shared);
    ui.window().on_close_requested(move || {
        let Some(ui) = weak.upgrade() else { return CloseRequestResponse::HideWindow };
        if ui.get_dirty() {
            request(&ui, &s, Pending::Close);
            return CloseRequestResponse::KeepWindowShown;
        }
        close(&ui, &s);
        CloseRequestResponse::HideWindow
    });
    Ok(ui)
}

/// Makes the window and shows it where it was last closed (else over Lightroom).
pub fn open(input: ManageInput, on_close: impl FnOnce(ManageClosed) + 'static) -> Result<PresetsWindow> {
    let saved = input.window;
    let ui = build(input, on_close)?;
    win::place(&ui, saved, Fit::Sized { size: (720.0, 480.0), min: (560.0, 360.0) });
    ui.show()?;
    Ok(ui)
}
