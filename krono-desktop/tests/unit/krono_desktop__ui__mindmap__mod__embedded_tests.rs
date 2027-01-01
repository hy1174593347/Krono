// Auto-moved from krono-desktop/src/ui/mindmap/mod.rs (mod embedded_tests)

//! 在完整的 Krono 帧里驱动内嵌编辑器，验证迁移过来的快捷键在
//! Krono 的快捷键系统、面板和焦点环境之下仍然生效。

use super::MindmapState;
use crate::app::KronoApp;
use crate::ui::ViewMode;
use eframe::egui::{self, Key, Pos2, Rect, Vec2};

fn key(k: Key) -> egui::Event {
    egui::Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    }
}

fn setup() -> (KronoApp, egui::Context, eframe::Frame, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!(
        "krono_mindmap_embedded_{}_{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let mut app = KronoApp::new_for_test(dir.clone());
    app.view_mode = ViewMode::Mindmap;
    app.active_mindmap = MindmapState::opened(
        mm_session::Session::blank_seeded(7),
        "map.xmind".to_string(),
    );
    let ctx = egui::Context::default();
    crate::ui::theme::setup_fonts(&ctx);
    (app, ctx, eframe::Frame::_new_kittest(), dir)
}

fn run_frame(
    app: &mut KronoApp,
    ctx: &egui::Context,
    frame: &mut eframe::Frame,
    events: Vec<egui::Event>,
) {
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1400.0, 900.0))),
            events,
            ..Default::default()
        },
        |ui| {
            eframe::App::ui(app, ui, frame);
        },
    );
    // 测试没有渲染后端，丢弃纹理增量，避免 Drop 断言。
    out.textures_delta.clear();
}

fn embedded(app: &mut KronoApp) -> Option<&mut mm_desktop::App> {
    app.active_mindmap.app.as_mut()
}

fn embedded_ref(app: &KronoApp) -> &mm_desktop::App {
    app.active_mindmap.app.as_ref().unwrap()
}

fn root_id(app: &KronoApp) -> String {
    let app = embedded_ref(app);
    let doc = app.session().doc();
    let root = doc.sheets()[app.sheet()].root;
    doc.topic(root).unwrap().id.clone()
}

#[test]
fn tab_adds_child_inside_full_krono_frame() {
    let (mut app, ctx, mut frame, dir) = setup();
    for _ in 0..3 {
        run_frame(&mut app, &ctx, &mut frame, vec![]);
    }
    let root = root_id(&app);
    embedded(&mut app).unwrap().select(Some(&root));
    run_frame(&mut app, &ctx, &mut frame, vec![]);
    let before = embedded_ref(&app).session().doc().live_count();

    run_frame(&mut app, &ctx, &mut frame, vec![key(Key::Tab)]);
    run_frame(&mut app, &ctx, &mut frame, vec![]);

    let mm = embedded_ref(&app);
    assert!(
        mm.is_editing(),
        "Krono 完整帧里按 Tab 应新增子主题并进入编辑：{:?}",
        mm.status()
    );
    assert_eq!(mm.session().doc().live_count(), before + 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn enter_adds_sibling_inside_full_krono_frame() {
    let (mut app, ctx, mut frame, dir) = setup();
    for _ in 0..3 {
        run_frame(&mut app, &ctx, &mut frame, vec![]);
    }
    let root = root_id(&app);
    embedded(&mut app).unwrap().select(Some(&root));
    run_frame(&mut app, &ctx, &mut frame, vec![]);
    let before = embedded_ref(&app).session().doc().live_count();

    run_frame(&mut app, &ctx, &mut frame, vec![key(Key::Enter)]);
    run_frame(&mut app, &ctx, &mut frame, vec![]);

    let mm = embedded_ref(&app);
    assert!(
        mm.is_editing(),
        "Krono 完整帧里按 Enter 应新增同级主题：{:?}",
        mm.status()
    );
    assert_eq!(mm.session().doc().live_count(), before + 1);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn delete_and_undo_inside_full_krono_frame() {
    let (mut app, ctx, mut frame, dir) = setup();
    for _ in 0..3 {
        run_frame(&mut app, &ctx, &mut frame, vec![]);
    }
    let root = root_id(&app);
    embedded(&mut app).unwrap().select(Some(&root));
    run_frame(&mut app, &ctx, &mut frame, vec![]);
    // Tab 加子主题，Enter 提交默认标题。
    run_frame(&mut app, &ctx, &mut frame, vec![key(Key::Tab)]);
    run_frame(&mut app, &ctx, &mut frame, vec![]);
    run_frame(&mut app, &ctx, &mut frame, vec![key(Key::Enter)]);
    run_frame(&mut app, &ctx, &mut frame, vec![]);
    assert_eq!(embedded_ref(&app).session().doc().live_count(), 2);

    // 选中新主题再删除。
    let child_id = {
        let doc = embedded_ref(&app).session().doc();
        let root_key = doc.sheets()[0].root;
        let child = doc.topic(root_key).unwrap().children()[0];
        doc.topic(child).unwrap().id.clone()
    };
    embedded(&mut app).unwrap().select(Some(&child_id));
    run_frame(&mut app, &ctx, &mut frame, vec![]);
    run_frame(&mut app, &ctx, &mut frame, vec![key(Key::Delete)]);
    run_frame(&mut app, &ctx, &mut frame, vec![]);
    assert_eq!(
        embedded_ref(&app).session().doc().live_count(),
        1,
        "Delete 应删除选中主题"
    );

    // Ctrl+Z 撤销。真实后端的修饰键里 `command` 与平台命令键同步置位
    // （Windows/Linux 上 command==ctrl，macOS 上 command==mac_cmd），
    // egui 的 consume_shortcut 按 `command` 匹配 COMMAND 快捷键，
    // 所以事件必须同时带上这两个位，否则匹配不上。
    let command = if cfg!(target_os = "macos") {
        egui::Modifiers::MAC_CMD | egui::Modifiers::COMMAND
    } else {
        egui::Modifiers::CTRL | egui::Modifiers::COMMAND
    };
    let undo = egui::Event::Key {
        key: Key::Z,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: command,
    };
    run_frame(&mut app, &ctx, &mut frame, vec![undo]);
    run_frame(&mut app, &ctx, &mut frame, vec![]);
    assert_eq!(
        embedded_ref(&app).session().doc().live_count(),
        2,
        "Ctrl/Cmd+Z 应能撤销删除"
    );
    let _ = std::fs::remove_dir_all(dir);
}
