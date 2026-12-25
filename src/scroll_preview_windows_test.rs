//! Native compositor regression. Run alone on an unlocked Windows desktop.
//! A synthetic sheet covers the sampled point. Only compare the two known
//! flat colors, never write a screen capture or send input.
use super::*;
use windows::{
    Win32::{
        Foundation::{HWND, POINT, RECT},
        Graphics::Gdi::{GetDC, GetPixel, ReleaseDC},
        UI::WindowsAndMessaging::{
            FindWindowW, GetWindowDisplayAffinity, GetWindowRect, GetWindowThreadProcessId,
            IsWindowVisible, WDA_EXCLUDEFROMCAPTURE, WindowFromPoint,
        },
    },
    core::PCWSTR,
};
use winit::platform::windows::EventLoopBuilderExtWindows;

const SHEET: &str = "Bediz preview test sheet";
const BACK: Color32 = Color32::from_rgb(32, 48, 80);
const FRONT: Color32 = Color32::from_rgb(56, 214, 186);

fn our_window(name: &str) -> HWND {
    let title: Vec<_> = name.encode_utf16().chain([0]).collect();
    let mut pid = 0;
    // SAFETY: The title is NUL-terminated. Only accept this test process.
    unsafe {
        let hwnd = FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())).unwrap();
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        assert_eq!(pid, std::process::id());
        hwnd
    }
}
fn check_pixel(preview: HWND, expected: Color32) {
    let mut rect = RECT::default();
    let sheet = our_window(SHEET);
    // SAFETY: Both handles belong to this process. The desktop DC is
    // released immediately after comparing one point inside our test sheet.
    let rgb = unsafe {
        assert!(IsWindowVisible(preview).as_bool());
        GetWindowRect(preview, &mut rect).unwrap();
        let point = POINT {
            x: (rect.left + rect.right) / 2,
            y: (rect.top + rect.bottom) / 2,
        };
        assert_eq!(
            WindowFromPoint(point),
            sheet,
            "preview must pass input to sheet"
        );
        let dc = GetDC(None);
        let color = GetPixel(dc, point.x, point.y);
        ReleaseDC(None, dc);
        color.0.to_le_bytes()
    };
    assert!(
        rgb[..3]
            .iter()
            .zip(expected.to_array())
            .all(|(a, b)| a.abs_diff(b) < 8),
        "unexpected pixel {rgb:?} for {expected:?}"
    );
}

#[derive(Default)]
struct PreviewCheck {
    frame: u32,
    texture: Option<egui::TextureHandle>,
    done: Arc<AtomicBool>,
}

impl eframe::App for PreviewCheck {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(BACK))
            .show(ctx, |_| {});
        let preview = Rect::from_min_size(Pos2::new(180., 170.), Vec2::new(148., 224.));
        let placing = self.frame < 4;
        let texture = self.texture.get_or_insert_with(|| {
            let thumb = image::RgbaImage::from_pixel(48, 64, image::Rgba(FRONT.to_array()));
            crate::capture_window::track_texture(load_texture(ctx, "scroll-preview", &thumb))
        });
        show_scroll_viewport(ctx, 1, preview, placing, true, |child| {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(Color32::BLACK))
                .show(child, |ui| {
                    ui.painter().image(
                        texture.id(),
                        ui.max_rect().shrink(8.),
                        Rect::from_min_max(Pos2::ZERO, Pos2::new(1., 1.)),
                        Color32::WHITE,
                    );
                });
        });
        if !placing {
            let hwnd = our_window(&crate::capture_window::scroll_title(1));
            crate::capture_window::win32::show_scroll_overlay(hwnd).unwrap();
            if self.frame == 14 {
                check_pixel(hwnd, FRONT);
                crate::capture_window::exclude_scroll_controls().unwrap();
            }
            if self.frame >= 24 {
                let mut affinity = 0;
                // SAFETY: Verified own window; the out pointer is live.
                unsafe {
                    GetWindowDisplayAffinity(hwnd, &mut affinity).unwrap();
                }
                assert_eq!(affinity, WDA_EXCLUDEFROMCAPTURE.0);
                check_pixel(hwnd, BACK);
                self.done.store(true, Ordering::Release);
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
        self.frame += 1;
        ctx.request_repaint_after(Duration::from_millis(55));
    }
}

#[test]
#[ignore = "requires an unlocked interactive Windows desktop and its own event loop"]
fn scroll_preview_visible_click_through_and_excluded() {
    let app = PreviewCheck::default();
    let done = app.done.clone();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(SHEET)
            .with_position([60., 60.])
            .with_inner_size([580., 440.])
            .with_decorations(false),
        event_loop_builder: Some(Box::new(|builder| {
            builder.with_any_thread(true);
        })),
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native(SHEET, options, Box::new(move |_| Ok(Box::new(app)))).unwrap();
    assert!(done.load(Ordering::Acquire));
}
