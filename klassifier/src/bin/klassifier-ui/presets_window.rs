//! Manage Presets: lists the keyword presets (`presets::list_presets`), shows the selected
//! one's text, and duplicates or deletes presets. Opened from the Classify Photos dialog,
//! which takes no input while it's open.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use anyhow::Result;
use slint::{CloseRequestResponse, ComponentHandle, Model, ModelRc, SharedString, VecModel};

use crate::presets::{self, Preset};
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
    presets: Vec<Preset>,
    selected: usize,
    renamed: Vec<(String, String)>,
    rows: Rc<VecModel<PresetRow>>,
    on_close: Option<Box<dyn FnOnce(ManageClosed)>>,
}

type Shared = Rc<RefCell<State>>;

/// Shows `index` (clamped): its row selected, its text in the editor.
fn show(ui: &PresetsWindow, state: &mut State, index: usize) {
    state.selected = index.min(state.presets.len().saturating_sub(1));
    ui.set_selected(state.selected as i32);
    let text = match state.presets.get(state.selected) {
        Some(preset) => match presets::read_preset_text(&preset.path) {
            Ok(text) => text,
            Err(e) => {
                ui.set_error(format!("Can't read {}: {e}", preset.path.display()).into());
                String::new()
            }
        },
        None => String::new(),
    };
    ui.set_text(text.into());
}

/// Lists the presets again and shows `select` (by name), else the same row index.
fn relist(ui: &PresetsWindow, state: &mut State, select: Option<&str>) {
    let listing = presets::list_presets(&state.builtin_dir, &state.user_dir);
    state.renamed.extend(listing.renamed.iter().cloned());
    let select = presets::current_name(select, &listing.renamed, &listing.presets);
    state.presets = listing.presets;
    state.rows.set_vec(
        state
            .presets
            .iter()
            .map(|p| PresetRow { name: SharedString::from(p.name.as_str()), builtin: p.builtin, dirty: false })
            .collect::<Vec<_>>(),
    );
    let index = select.and_then(|name| state.presets.iter().position(|p| p.name == name)).unwrap_or(state.selected);
    show(ui, state, index);
}

/// Hides the window and hands over what it ended with (once).
fn close(ui: &PresetsWindow, state: &Shared) {
    let window = win::geometry(ui.window());
    let _ = ui.hide();
    let mut state = state.borrow_mut();
    let closed = ManageClosed {
        selected: state.presets.get(state.selected).map(|p| p.name.clone()),
        renamed: std::mem::take(&mut state.renamed),
        window,
    };
    if let Some(on_close) = state.on_close.take() {
        drop(state);
        on_close(closed);
    }
}

/// Makes the window, not yet placed or shown; `on_close` runs once when it closes.
pub fn build(input: ManageInput, on_close: impl FnOnce(ManageClosed) + 'static) -> Result<PresetsWindow> {
    let ui = PresetsWindow::new()?;
    ui.set_mono_font(MONO_FONT.into());
    let rows = Rc::new(VecModel::<PresetRow>::default());
    ui.set_presets(ModelRc::from(rows.clone() as Rc<dyn Model<Data = PresetRow>>));
    let state: Shared = Rc::new(RefCell::new(State {
        builtin_dir: input.builtin_dir,
        user_dir: input.user_dir,
        presets: Vec::new(),
        selected: 0,
        renamed: Vec::new(),
        rows,
        on_close: Some(Box::new(on_close)),
    }));
    relist(&ui, &mut state.borrow_mut(), input.select.as_deref());

    let (weak, s) = (ui.as_weak(), state.clone());
    ui.on_select(move |index| {
        if let Some(ui) = weak.upgrade() {
            ui.set_error(SharedString::default());
            show(&ui, &mut s.borrow_mut(), index.max(0) as usize);
        }
    });
    let (weak, s) = (ui.as_weak(), state.clone());
    ui.on_duplicate(move || {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = s.borrow_mut();
        let Some(source) = state.presets.get(state.selected).cloned() else { return };
        match presets::duplicate_preset(&source, &state.user_dir, &state.presets) {
            Ok(copy) => {
                ui.set_error(SharedString::default());
                relist(&ui, &mut state, Some(&copy.name));
            }
            Err(e) => ui.set_error(format!("Can't duplicate {}: {e}", source.name).into()),
        }
    });
    let (weak, s) = (ui.as_weak(), state.clone());
    ui.on_delete(move || {
        let Some(ui) = weak.upgrade() else { return };
        let mut state = s.borrow_mut();
        let Some(preset) = state.presets.get(state.selected).cloned() else { return };
        match presets::delete_preset(&preset) {
            Ok(()) => {
                ui.set_error(SharedString::default());
                // The same row index: the preset that was below it.
                relist(&ui, &mut state, None);
            }
            Err(e) => ui.set_error(format!("Can't delete {}: {e}", preset.name).into()),
        }
    });
    let (weak, s) = (ui.as_weak(), state.clone());
    ui.on_done(move || {
        if let Some(ui) = weak.upgrade() {
            close(&ui, &s);
        }
    });
    let (weak, s) = (ui.as_weak(), state);
    ui.window().on_close_requested(move || {
        if let Some(ui) = weak.upgrade() {
            close(&ui, &s);
        }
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
