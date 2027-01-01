//! Render the real workspace into a private texture, never the desktop.
//! Opt-in only. See docs/SHOWCASE.md. The temporary library contains synthetic projects.
use super::*;
use crate::{album, document::AnnotationKind, templates::annotation};
use eframe::egui_wgpu::{Renderer, ScreenDescriptor};
use egui::{Color32, FontId, pos2, vec2};
use std::path::Path;

fn render(ctx: &egui::Context, output: egui::FullOutput, size: [u32; 2]) -> image::RgbaImage {
    let [width, height] = size;
    assert_eq!(width % 64, 0);
    let instance = wgpu::Instance::default();
    let gpu = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
    let (device, queue) = pollster::block_on(gpu.request_device(&Default::default())).unwrap();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let target = device.create_texture(&wgpu::TextureDescriptor {
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        format,
        mip_level_count: 1,
        sample_count: 1,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        dimension: wgpu::TextureDimension::D2,
        label: None,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(width * height * 4),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut renderer = Renderer::new(&device, format, Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    let pixels_per_point = output.pixels_per_point;
    let screen = ScreenDescriptor {
        size_in_pixels: size,
        pixels_per_point,
    };
    for (id, delta) in &output.textures_delta.set {
        renderer.update_texture(&device, &queue, *id, delta);
    }
    let jobs = ctx.tessellate(output.shapes, pixels_per_point);
    let commands = renderer.update_buffers(&device, &queue, &mut encoder, &jobs, &screen);
    {
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        renderer.render(&mut pass.forget_lifetime(), &jobs, &screen);
    }
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: None,
            },
        },
        target.size(),
    );
    queue.submit(commands.into_iter().chain([encoder.finish()]));
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let pixels = slice.get_mapped_range().to_vec();
    image::RgbaImage::from_raw(width, height, pixels).unwrap()
}

fn input(width: f32, height: f32, scale: f32, time: f64) -> egui::RawInput {
    let mut i = egui::RawInput {
        time: Some(time),
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(width, height))),
        ..Default::default()
    };
    i.viewports
        .get_mut(&egui::ViewportId::ROOT)
        .unwrap()
        .native_pixels_per_point = Some(scale);
    i
}

// A fictional dashboard to annotate, built without importing any real captures.
fn example(title: &str, variant: usize) -> Document {
    let ctx = egui::Context::default();
    let output = ctx.run(input(1024., 640., 1., 0.), |ctx| {
        let p = ctx.layer_painter(egui::LayerId::background());
        let ink = Color32::from_rgb(19, 39, 65);
        let blue = [
            Color32::from_rgb(60, 94, 224),
            Color32::from_rgb(231, 113, 47),
            Color32::from_rgb(9, 153, 141),
            Color32::from_rgb(130, 74, 191),
        ][variant % 4];
        let teal = Color32::from_rgb(6, 137, 126);
        let cloud = Color32::from_rgb(238, 243, 250);
        let grey = Color32::from_rgb(83, 99, 122);
        let text = |x, y, t: &str, s, c| {
            p.text(
                pos2(x, y),
                egui::Align2::LEFT_TOP,
                t,
                FontId::proportional(s),
                c,
            );
        };
        let panel = |x, y, w, h, r, c| {
            p.rect_filled(Rect::from_min_size(pos2(x, y), vec2(w, h)), r, c);
        };
        panel(0., 0., 1024., 640., 0, cloud);
        panel(0., 0., 1024., 86., 0, if variant == 0 { ink } else { blue });
        text(38., 24., "Northstar", 29., Color32::WHITE);
        text(
            718.,
            32.,
            "Team dashboard    /    2026",
            19.,
            Color32::WHITE,
        );
        text(38., 118., title, 33., ink);
        for (i, (name, value, color)) in [
            ("Completed", "128", teal),
            ("In progress", "24", blue),
            ("In review", "12", ink),
        ]
        .into_iter()
        .enumerate()
        {
            let x = 38. + i as f32 * 321.;
            panel(x, 190., 306., 112., 18, Color32::WHITE);
            panel(x + 21., 215., 5., 60., 3, color);
            text(x + 42., 207., name, 20., grey);
            text(x + 42., 234., value, 39., color);
        }
        panel(38., 324., 948., 280., 18, Color32::WHITE);
        text(68., 347., "Weekly completions", 23., ink);
        for i in 0..4 {
            panel(70., 405. + i as f32 * 42., 880., 2., 0, cloud);
        }
        for (i, (name, h)) in [
            ("Mon", 63.),
            ("Tue", 84.),
            ("Wed", 56.),
            ("Thu", 110.),
            ("Fri", 143.),
            ("Sat", 89.),
            ("Sun", 100.),
        ]
        .into_iter()
        .enumerate()
        {
            let h = if variant == 0 {
                h
            } else {
                42. + ((variant * 31 + i * 17) * (i + 3) % 103) as f32
            };
            let x = 93. + i as f32 * 126.;
            panel(x, 552. - h, 72., h, 8, if i == 4 { teal } else { blue });
            text(x + 16., 562., name, 19., grey);
        }
    });
    Document {
        image: Arc::new(render(&ctx, output, [1024, 640])),
        annotations: vec![],
        geometry: Default::default(),
    }
}

#[test]
#[ignore = "opt-in GPU rendering of fictional examples for the website and Store"]
fn render_showcase() {
    let out =
        PathBuf::from(std::env::var_os("BEDIZ_SHOWCASE_DIR").expect("Set BEDIZ_SHOWCASE_DIR"));
    std::fs::create_dir_all(&out).unwrap();
    let library = tempfile::tempdir().unwrap();
    let mut project = example("Project overview", 0);
    let root = library.path();
    for (i, title) in [
        "Launch checklist",
        "Weekly sales",
        "Support tickets",
        "Weekly visitors",
        "Trial accounts",
        "Active members",
        "Sprint review",
        "Weekly signups",
        "Product reports",
    ]
    .into_iter()
    .enumerate()
    {
        let path = root.join(format!("{title}.myimage"));
        document::save_project(&example(title, i + 1), &path).unwrap();
        let time = std::time::SystemTime::now()
            - std::time::Duration::from_secs(if i < 4 {
                60 * (i + 1) as u64
            } else {
                86400 + 60 * i as u64
            });
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(time)
            .unwrap();
    }
    let mut note = project.clone();
    let mut callout = annotation(AnnotationKind::Callout, [213., 372., 296., 76.]);
    callout.text = "Friday leads".into();
    callout.font_size = 31.;
    callout.color = [30, 76, 195, 255];
    callout.tail = Some(crate::document::Point { x: 580., y: 425. });
    note.annotations.push(callout);
    scene(&out, root, "callout", &note);
    for (i, x) in [256., 577., 898.].into_iter().enumerate() {
        let mut marker = annotation(AnnotationKind::Step, [x, 213., 58., 58.]);
        marker.step_number = i as u32 + 1;
        marker.color = [195, 61, 33, 255];
        note.annotations.push(marker);
    }
    scene(&out, root, "numbered", &note);
    let mut mask = project.clone();
    let mut blur = annotation(AnnotationKind::Blur, [47., 235., 117., 62.]);
    blur.effect_size = 26;
    mask.annotations.push(blur);
    scene(&out, root, "blur", &mask);
    for name in [
        "home", "capture", "window", "video", "steps", "create", "editor", "arrow", "marked",
        "albums", "gallery", "filtered", "storage", "library", "move", "chosen", "review",
        "commands", "welcome",
    ] {
        if name == "arrow" {
            let mut arrow = annotation(AnnotationKind::Arrow, [420., 409., 153., 55.]);
            arrow.color = [236, 66, 49, 255];
            arrow.stroke_width = 8.;
            project.annotations.push(arrow);
        }
        if name == "marked" {
            let mut mark = annotation(AnnotationKind::RoundedRectangle, [546., 394., 108., 193.]);
            mark.fill = false;
            mark.color = [236, 66, 49, 255];
            mark.stroke_width = 6.;
            project.annotations.push(mark);
            document::save_project(&project, &library.path().join("Weekly review.myimage"))
                .unwrap();
            for (i, title) in ["Product design", "Weekly updates", "Release notes"]
                .iter()
                .enumerate()
            {
                let path = album::create(library.path(), title, album::Layout::Walkthrough)
                    .unwrap()
                    .0;
                let mut example = project.clone();
                example.annotations.truncate(i);
                if i != 1 {
                    for p in Arc::make_mut(&mut example.image).pixels_mut() {
                        if p[2] > p[0].saturating_add(80) {
                            *p = if i == 0 {
                                image::Rgba([133, 86, 207, 255])
                            } else {
                                image::Rgba([225, 113, 36, 255])
                            };
                        }
                    }
                }
                album::append(&path, &example, "Dashboard", None).unwrap();
            }
        }
        scene(&out, library.path(), name, &project);
    }
}

fn scene(out: &Path, root: &Path, name: &str, doc: &Document) {
    let ctx = egui::Context::default();
    let mut app = MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
    app.guide_open = name == "welcome";
    app.settings.recents_open = false;
    app.displays = vec![capture::DisplayInfo {
        id: 1,
        name: "Display".into(),
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
        scale_factor: 1.,
        is_primary: true,
    }];
    app.settings.output_dir = root.to_owned();
    app.view = match name {
        "capture" | "window" | "video" => {
            // Demo mode only reads this label. No capture or file action is dispatched.
            app.settings.output_dir = Path::new("Pictures").join("Bediz");
            app.settings.capture_mode = match name {
                "window" => capture::CaptureMode::Window,
                "video" => capture::CaptureMode::Video,
                _ => capture::CaptureMode::Region,
            };
            View::Capture
        }
        "steps" => {
            app.steps.setup = true;
            View::Home
        }
        "create" => View::Create,
        "editor" | "arrow" | "marked" | "callout" | "numbered" | "blur" => {
            app.install_document_state(doc.clone(), None);
            app.editor.run_tool(
                match name {
                    "callout" => "Callout",
                    "numbered" => "Step",
                    "blur" => "Blur",
                    _ => "Arrow",
                },
                app.document.as_mut().unwrap(),
                &mut app.history,
            );
            View::Editor
        }
        "albums" => View::Albums,
        "gallery" | "filtered" | "library" | "storage" => View::Library,
        "move" | "chosen" | "review" => {
            app.library_action(
                &ctx,
                LibraryAction::MoveToAlbum(vec![root.join("Weekly review.myimage")]),
            );
            View::Library
        }
        "commands" => {
            app.commands.begin();
            View::Home
        }
        _ => View::Home,
    };
    let mut frames = egui::FullOutput::default();
    let loading = matches!(
        name,
        "albums"
            | "library"
            | "gallery"
            | "filtered"
            | "storage"
            | "blur"
            | "move"
            | "chosen"
            | "review"
    );
    let frame_count = if matches!(
        name,
        "library" | "gallery" | "storage" | "filtered" | "chosen" | "move" | "review"
    ) {
        105 // Let the thumbnail workers finish decoding the two day groups.
    } else if loading {
        40
    } else {
        5
    };
    for n in 0..frame_count {
        if n == 18 {
            match name {
                "library" => app
                    .library
                    .showcase_filter("", Some(root.join("Weekly review.myimage"))),
                "filtered" => app.library.showcase_filter("Weekly", None),
                "storage" => app.library.organizer = Some(crate::library_panel::Organizer::Storage),
                _ => {}
            }
        }
        if matches!(name, "chosen" | "review")
            && n == 28
            && let Some(FileDialog::MoveToAlbum { picker, .. }) = &mut app.file_dialog
        {
            let path = std::fs::read_dir(root)
                .unwrap()
                .flatten()
                .map(|e| e.path())
                .find(|p| {
                    album::is_album(p)
                        && p.file_name().unwrap().to_string_lossy().contains("Weekly")
                })
                .unwrap();
            if name == "chosen" {
                picker.destination = Some(path);
            } else {
                picker.review_created(path);
            }
        }
        if n == 1 {
            ctx.set_zoom_factor(1.0);
        }
        let mut raw = input(1280., 800., 2., f64::from(n) * 0.25);
        if name == "commands" && n == 2 {
            raw.events.push(egui::Event::Text("record".into()));
        }
        frames.append(ctx.run(raw, |ctx| {
            app.handle_events(ctx);
            app.workspace_panels(ctx);
            app.commands_ui(ctx);
            app.step_setup_ui(ctx);
            let _ = app.library.show_organizer(ctx);
            app.file_dialog_ui(ctx);
            let _ = crate::onboarding::show(
                ctx,
                &mut app.guide_open,
                &app.app_icon,
                &app.settings.capture_shortcut,
            );
        }));
        if loading {
            std::thread::sleep(std::time::Duration::from_millis(24));
        }
    }
    assert_eq!(frames.pixels_per_point, 2.);
    assert!(app.error.is_none(), "{name} {:?}", app.error);
    let image = render(&ctx, frames, [2560, 1600]);
    image.save(out.join(format!("{name}.png"))).unwrap();
}
