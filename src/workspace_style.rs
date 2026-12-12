//! Workspace presentation is local to one egui context. Switching it never
//! replaces the editor, its pinned tools, or the active document.
use super::{GuiFinish, Palette};
use eframe::egui::{self, Color32, FontId, Id};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceStyle {
    #[default]
    Daylight,
    NightStudio,
    Linen,
}

impl WorkspaceStyle {
    pub const ALL: [Self; 3] = [Self::Daylight, Self::NightStudio, Self::Linen];

    pub fn label(self) -> &'static str {
        match self {
            Self::Daylight => "Daylight",
            Self::NightStudio => "Night Studio",
            Self::Linen => "Linen",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Daylight => "Labeled tools across the top",
            Self::NightStudio => "Floating tools below the image",
            Self::Linen => "Vertical tools on the left",
        }
    }

    pub fn palette(self, finish: GuiFinish) -> Palette {
        match self {
            Self::Daylight => finish.palette(),
            // Keep white text legible on ordinary filled buttons. Lavender is
            // paired with dark text on the dock and the Capture button.
            Self::NightStudio => Palette::from_hex([
                0xf6f6fd, 0xb9bac9, 0x6647bf, 0x13151d, 0x1c1e28, 0xbbacff, 0x403b60, 0x3c3f4d,
                0x151720, 0x8668e1, 0x23252f,
            ]),
            Self::Linen => Palette::from_hex([
                0x243831, 0x586b63, 0x126951, 0x18352d, 0xf9f7f0, 0x9ee8cd, 0xdbeee3, 0xe2ded2,
                0xeeeae0, 0x28806a, 0xfffdf8,
            ]),
        }
    }
}

pub fn workspace(ctx: &egui::Context) -> WorkspaceStyle {
    ctx.data(|d| d.get_temp(Id::new("workspace-style")))
        .unwrap_or_default()
}

pub fn set_workspace(ctx: &egui::Context, style: WorkspaceStyle, finish: GuiFinish) {
    ctx.data_mut(|d| d.insert_temp(Id::new("workspace-style"), style));
    super::set_finish(ctx, finish);
}

/// Use the shipped faces in the UI as well. Standalone controls also work in
/// contexts that haven't installed Bediz's fonts yet.
pub fn heading(ctx: &egui::Context, size: f32) -> FontId {
    if ctx
        .data(|d| d.get_temp::<bool>(Id::new("bediz-ui-faces")))
        .unwrap_or(false)
    {
        let face = if workspace(ctx) == WorkspaceStyle::Linen && size >= 16. {
            "CrimsonText-Bold"
        } else {
            "Lato-Bold"
        };
        FontId::new(size, egui::FontFamily::Name(face.into()))
    } else {
        FontId::proportional(size)
    }
}

impl Palette {
    /// Accent on a neutral surface, including dark panels.
    pub fn highlight(self) -> Color32 {
        if self.is_dark() {
            self.ginger
        } else {
            self.accent
        }
    }

    pub fn on_highlight(self) -> Color32 {
        if self.is_dark() {
            self.navy
        } else {
            Color32::WHITE
        }
    }

    pub fn stage(self) -> Color32 {
        if self.is_dark() { self.navy } else { self.base }
    }
}
