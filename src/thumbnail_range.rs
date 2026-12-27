//! Keyboard ranges follow the displayed order, independent of the open document.
use eframe::egui;

pub(crate) fn can_select(ui: &egui::Ui, focus: Option<egui::Id>) -> bool {
    focus.is_some_and(|id| ui.memory(|m| m.has_focus(id)))
        && ui.is_enabled()
        && !egui::Popup::is_any_open(ui.ctx())
        && ui.input(|i| i.focused && !i.pointer.any_down())
}

pub(crate) fn clear_requested(ui: &egui::Ui, focus: egui::Id) -> bool {
    // Escape can release focus before the widget runs, even just after a click.
    if ui.is_enabled()
        && !egui::Popup::is_any_open(ui.ctx())
        && ui.memory(|m| {
            m.has_focus(focus) || (m.focused().is_none() && m.had_focus_last_frame(focus))
        })
        && ui.input_mut(|i| {
            i.focused
                && !i.pointer.any_down()
                && i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)
        })
    {
        ui.memory_mut(|m| m.surrender_focus(focus));
        ui.ctx().request_repaint();
        return true;
    }
    false
}

/// A short row may have no thumbnail in the intended column. Keep that
/// column with the moving end so the next full row can restore it.
#[derive(Clone, Copy)]
pub(crate) struct Endpoint<T> {
    pub item: T,
    column: Option<usize>,
}

impl<T> Endpoint<T> {
    pub(crate) fn new(item: T) -> Self {
        Self { item, column: None }
    }

    pub(crate) fn map<U>(self, f: impl FnOnce(T) -> U) -> Endpoint<U> {
        Endpoint {
            item: f(self.item),
            column: self.column,
        }
    }
}

impl Endpoint<usize> {
    fn step_row(&mut self, starts: &[usize], len: usize, down: bool) {
        let row = starts.partition_point(|&start| start <= self.item) - 1;
        let next = if down { row + 1 } else { row.saturating_sub(1) };
        if next == row || next >= starts.len() {
            return;
        }
        let column = self.column.unwrap_or(self.item - starts[row]);
        let last = starts.get(next + 1).copied().unwrap_or(len) - 1;
        let desired = starts[next] + column;
        self.item = desired.min(last);
        self.column = (desired > last).then_some(column);
    }
}

/// Resolve the endpoint lazily. A held key can send several events in a frame,
/// but we only need to find the current item and build the new range once.
/// Row starts index the displayed items, excluding headers. Recents has no rows.
pub(crate) fn target<T>(
    ctx: &egui::Context,
    len: usize,
    row_starts: &[usize],
    anchor: &T,
    endpoint: Option<&Endpoint<T>>,
    index_of: impl FnOnce(&T) -> Option<usize>,
) -> Option<Endpoint<usize>> {
    use egui::Key::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp};
    let last = len.checked_sub(1)?;
    let direction = |event: &egui::Event| match event {
        egui::Event::Key {
            key: key @ (ArrowLeft | ArrowRight | ArrowUp | ArrowDown),
            pressed: true,
            modifiers,
            ..
        } if *modifiers == egui::Modifiers::SHIFT
            && (!row_starts.is_empty() || matches!(key, ArrowLeft | ArrowRight)) =>
        {
            Some(*key)
        }
        _ => None,
    };
    if !ctx.input(|input| input.events.iter().any(|e| direction(e).is_some())) {
        return None;
    }
    let mut end = Endpoint {
        item: index_of(endpoint.map_or(anchor, |e| &e.item))?,
        column: endpoint.and_then(|e| e.column),
    };
    ctx.input_mut(|input| {
        input.events.retain(|event| {
            let Some(key) = direction(event) else {
                return true;
            };
            match key {
                ArrowRight => end = Endpoint::new((end.item + 1).min(last)),
                ArrowLeft => end = Endpoint::new(end.item.saturating_sub(1)),
                ArrowUp | ArrowDown => end.step_row(row_starts, len, key == ArrowDown),
                _ => unreachable!(),
            }
            false
        });
    });
    // Cancel egui's deferred jump to a neighboring button.
    ctx.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
    Some(end)
}

/// Virtual galleries only create widgets for visible rows. Reveal the target
/// before layout so its real card can take focus on this very frame.
pub(crate) fn gallery_scroll(
    ui: &egui::Ui,
    salt: impl std::hash::Hash + Copy,
    target_top: Option<f32>,
    row_height: f32,
) -> egui::ScrollArea {
    let scroll = egui::ScrollArea::vertical()
        .id_salt(salt)
        .auto_shrink([false; 2]);
    let Some(top) = target_top else {
        return scroll;
    };
    let id = ui.make_persistent_id(egui::Id::new(salt));
    let previous = egui::scroll_area::State::load(ui.ctx(), id)
        .unwrap_or_default()
        .offset
        .y;
    let bottom = top + row_height;
    let offset = previous.max(bottom - ui.available_height()).min(top);
    scroll.vertical_scroll_offset(offset)
}
