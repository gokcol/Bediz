//! Exercise the actual dialogs rather than checking source strings. Only the
//! temporary test library is visible, and no destructive action is activated.
use super::*;
use egui::{Event, Key, Modifiers, PointerButton};

#[derive(Clone, Copy, Debug)]
enum Case {
    About,
    Updates,
    Help,
    Settings,
    Commands,
    Search,
    Hotkey,
    Steps,
    Recovery,
    Import,
    Storage,
    ChangeStorage,
    Trash,
    Rename,
    AlbumDetails,
    MoveToAlbum,
    MoveToLibrary,
    Info,
}
use Case::*;

impl Case {
    fn open(self, app: &mut MyImageApp, ctx: &egui::Context, path: PathBuf) {
        app.guide_open = false;
        match self {
            About => app.about_open = true,
            Updates => app.updates.open = true,
            Help => app.help.open = true,
            Settings => app.appearance_open = true,
            Commands => app.commands.begin(),
            Search => app.discovery.open = true,
            Hotkey => app.open_capture_hotkey(ctx),
            Steps => app.steps.setup = true,
            Recovery => app.recovery.prompt = true,
            _ => {
                app.file_dialog = Some(match self {
                    Import => FileDialog::ImportNotes(vec!["Import complete".into()]),
                    Storage => FileDialog::Storage,
                    ChangeStorage => FileDialog::ChangeStorage {
                        destination: path.with_extension("folder"),
                        move_existing: false,
                    },
                    Trash => FileDialog::Trash {
                        paths: vec![path],
                        skip_confirmation: true,
                    },
                    Rename => FileDialog::Rename {
                        path,
                        name: "New name".into(),
                        error: None,
                    },
                    AlbumDetails => FileDialog::AlbumDetails {
                        path,
                        title: "Draft title".into(),
                        description: "Draft".into(),
                    },
                    MoveToAlbum => FileDialog::MoveToAlbum {
                        paths: vec![path],
                        picker: Default::default(),
                    },
                    MoveToLibrary => FileDialog::MoveToLibrary {
                        album: path,
                        ids: [1].into_iter().collect(),
                    },
                    Info => FileDialog::Info(path),
                    _ => unreachable!(),
                })
            }
        }
    }
    fn draw(self, app: &mut MyImageApp, ctx: &egui::Context) {
        match self {
            About => app.about_ui(ctx, &eframe::Frame::_new_kittest()),
            Updates => app.updates_ui(ctx, &eframe::Frame::_new_kittest()),
            Help => app.help.show(ctx, &app.settings.capture_shortcut),
            Settings => app.appearance_ui(ctx),
            Commands => app.commands_ui(ctx),
            Search => app.discovery_ui(ctx),
            Hotkey => app.capture_hotkey_ui(ctx),
            Steps => app.step_setup_ui(ctx),
            Recovery => app.recovery_ui(ctx),
            _ => app.file_dialog_ui(ctx),
        }
    }
    fn is_open(self, app: &MyImageApp) -> bool {
        match self {
            About => app.about_open,
            Updates => app.updates.open,
            Help => app.help.open,
            Settings => app.appearance_open,
            Commands => app.commands.open,
            Search => app.discovery.open,
            Hotkey => app.capture_hotkey_editor.is_some(),
            Steps => app.steps.setup,
            Recovery => app.recovery.prompt,
            _ => app.file_dialog.is_some(),
        }
    }
    fn actions(self) -> &'static [&'static str] {
        match self {
            About | Updates => &["Close"],
            Settings | Storage | Info => &["Done"],
            Recovery => &["Decide later"],
            Import => &["Continue"],
            Hotkey => &["Cancel", "Save shortcut"],
            Steps => &["Cancel"],
            ChangeStorage => &["Cancel", "Use folder"],
            Trash => &["Cancel", "Move to Trash"],
            Rename => &["Cancel", "Rename"],
            AlbumDetails => &["Cancel", "Save details"],
            MoveToAlbum => &["Cancel", "Review move"],
            MoveToLibrary => &["Cancel", "Move image"],
            Help | Commands | Search => &[],
        }
    }
}

#[test]
fn dialog_controls_close_safely_and_expose_expected_actions() {
    for case in [
        About,
        Updates,
        Help,
        Settings,
        Commands,
        Search,
        Hotkey,
        Steps,
        Recovery,
        Import,
        Storage,
        ChangeStorage,
        Trash,
        Rename,
        AlbumDetails,
        MoveToAlbum,
        MoveToLibrary,
        Info,
    ] {
        for esc in [false, true] {
            let ctx = egui::Context::default();
            let mut app =
                MyImageApp::with_context(&ctx, false, Arc::new(AtomicBool::new(false)), true);
            let root = tempfile::tempdir().unwrap();
            app.settings.output_dir = root.path().to_owned();
            app.settings.confirm_trash = true;
            let path = root.path().join("Original.png");
            image::RgbaImage::new(20, 20).save(&path).unwrap();
            let original = std::fs::read(&path).unwrap();
            case.open(&mut app, &ctx, path.clone());
            ctx.set_zoom_factor(1.);
            ctx.enable_accesskit();
            let size = if esc {
                Vec2::new(700., 480.)
            } else {
                Vec2::new(1080., 820.)
            };
            let screen = Rect::from_min_size(Pos2::ZERO, size);
            let frame = |app: &mut MyImageApp, events| {
                ctx.run(
                    egui::RawInput {
                        screen_rect: Some(screen),
                        events,
                        ..Default::default()
                    },
                    |ctx| case.draw(app, ctx),
                )
            };
            for _ in 0..3 {
                frame(&mut app, vec![]);
            }
            let output = frame(&mut app, vec![]);
            assert!(case.is_open(&app), "{case:?} closed without input");
            let tree = output.platform_output.accesskit_update.unwrap();
            let close = match case {
                Help => "Close Help",
                MoveToAlbum => "Cancel move",
                _ => "Close dialog",
            };
            let mut labels = vec![];
            let bounds = tree
                .nodes
                .iter()
                .find_map(|(_, n)| (n.label() == Some(close)).then(|| n.bounds()).flatten())
                .unwrap_or_else(|| panic!("{case:?} missing {close}"));
            let pos = Pos2::new(
                (bounds.x0 + bounds.x1) as f32 / 2.,
                (bounds.y0 + bounds.y1) as f32 / 2.,
            );
            assert!(
                screen.contains(pos),
                "{case:?} close button outside {screen:?}"
            );
            if esc {
                frame(
                    &mut app,
                    vec![Event::Key {
                        key: Key::Escape,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Modifiers::NONE,
                    }],
                );
            } else {
                for shape in &output.shapes {
                    if let egui::Shape::Text(text) = &shape.shape {
                        labels.push(text.galley.job.text.as_str());
                    }
                }
                for label in case.actions() {
                    assert!(
                        labels.contains(label)
                            || tree.nodes.iter().any(|(_, n)| n.label() == Some(*label)),
                        "{case:?} missing {label}"
                    );
                }
                for pressed in [true, false] {
                    frame(
                        &mut app,
                        vec![
                            Event::PointerMoved(pos),
                            Event::PointerButton {
                                pos,
                                pressed,
                                button: PointerButton::Primary,
                                modifiers: Modifiers::NONE,
                            },
                        ],
                    );
                }
            }
            assert!(!case.is_open(&app), "{case:?} did not close, escape={esc}");
            assert!(
                !app.busy && !app.steps.active() && app.settings.confirm_trash,
                "{case:?} triggered an action"
            );
            assert_eq!(app.settings.output_dir, root.path());
            assert_eq!(std::fs::read(path).unwrap(), original);
        }
    }
}
