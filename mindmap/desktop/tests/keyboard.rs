//! 键盘行为诊断测试：不开真实窗口，手动驱动 egui 帧，
//! 验证迁移到 Krono（egui 0.37）后画布快捷键仍然生效。
//!
//! `frame` 里复刻了 `crate::ui::mindmap::render_mindmap_view` 的焦点让渡：
//! Krono 外壳的组件会在当帧抢先拿走 egui 的 Tab/方向键焦点，内嵌编辑器
//! 运行前必须把非文本输入的焦点释放掉，普通快捷键才能到达画布。

use eframe::egui::{self, Key, Modifiers};
use mm_desktop::App;
use mm_session::Session;

fn screen() -> egui::Rect {
    egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1200.0, 800.0))
}

/// 与 render_mindmap_view 相同的焦点让渡：焦点不在文本输入上时释放。
fn release_non_text_focus(ctx: &egui::Context) {
    // load_state 内部拿写锁（ctx.data_mut），不能嵌在 ctx.memory
    // 的读锁闭包里（read→write 重入会死锁），先取 id 再到锁外查询。
    let focused = ctx.memory(|m| m.focused());
    let keep = focused.is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some());
    if !keep && ctx.egui_wants_keyboard_input() {
        ctx.memory_mut(|m| {
            if let Some(focused) = m.focused() {
                m.surrender_focus(focused);
            }
        });
    }
}

fn frame(ctx: &egui::Context, app: &mut App, events: Vec<egui::Event>) {
    let mut out = ctx.run_ui(
        egui::RawInput {
            screen_rect: Some(screen()),
            events,
            ..Default::default()
        },
        |ui| {
            release_non_text_focus(ctx);
            egui::CentralPanel::default().show(ui, |ui| app.ui(ui));
        },
    );
    // 测试里没有渲染后端，纹理增量直接丢掉，避免 Drop 断言。
    out.textures_delta.clear();
}

fn key(k: Key) -> egui::Event {
    egui::Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    }
}

fn key_mod(k: Key, modifiers: Modifiers) -> egui::Event {
    egui::Event::Key {
        key: k,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

fn root_id(app: &App) -> String {
    let doc = app.session().doc();
    let root = doc.sheets()[app.sheet()].root;
    doc.topic(root).unwrap().id.clone()
}

fn titles(app: &App) -> Vec<String> {
    let doc = app.session().doc();
    let root = doc.sheets()[app.sheet()].root;
    doc.walk(root)
        .map(|k| doc.topic(k).unwrap().title_str().to_string())
        .collect()
}

fn fresh() -> (egui::Context, App) {
    let ctx = egui::Context::default();
    let mut app = App::new(
        Session::blank_seeded(7),
        Box::new(mm_desktop::SystemDialogs),
    );
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![]);
    }
    (ctx, app)
}

#[test]
fn tab_adds_child_and_enters_editing() {
    let (ctx, mut app) = fresh();
    let root = root_id(&app);
    app.select(Some(&root));
    frame(&ctx, &mut app, vec![]);
    let before = app.session().doc().live_count();

    frame(&ctx, &mut app, vec![key(Key::Tab)]);
    frame(&ctx, &mut app, vec![]);

    assert!(
        app.is_editing(),
        "Tab 应新增子主题并进入编辑：{:?}",
        app.status()
    );
    assert_eq!(app.session().doc().live_count(), before + 1);
}

#[test]
fn enter_adds_sibling() {
    let (ctx, mut app) = fresh();
    let root = root_id(&app);
    app.select(Some(&root));
    frame(&ctx, &mut app, vec![]);
    let before = app.session().doc().live_count();

    frame(&ctx, &mut app, vec![key(Key::Enter)]);
    frame(&ctx, &mut app, vec![]);

    assert!(
        app.is_editing(),
        "Enter 应新增同级主题并进入编辑：{:?}",
        app.status()
    );
    assert_eq!(app.session().doc().live_count(), before + 1);
}

#[test]
fn arrow_keys_navigate_tree() {
    let (ctx, mut app) = fresh();
    let root = root_id(&app);
    app.select(Some(&root));
    frame(&ctx, &mut app, vec![]);
    // 先造一个子主题，方向键才有地方可去。
    frame(&ctx, &mut app, vec![key(Key::Tab)]);
    frame(&ctx, &mut app, vec![]);
    frame(&ctx, &mut app, vec![key(Key::Enter)]);
    frame(&ctx, &mut app, vec![]);
    app.select(Some(&root));
    frame(&ctx, &mut app, vec![]);

    frame(&ctx, &mut app, vec![key(Key::ArrowRight)]);
    frame(&ctx, &mut app, vec![]);
    let selected = app.selected().map(str::to_string);
    assert!(selected.is_some(), "方向键应能移动选择");
    assert_ne!(selected.as_deref(), Some(root.as_str()));
}

/// 模拟 Krono 的真实场景：外壳里有一个一直渲染、对焦点感兴趣的组件
/// （比如滑条）。按 Tab 时它会抢先拿焦点，但焦点让渡后画布快捷键仍应生效。
#[test]
fn tab_works_with_external_focusable_widget() {
    let ctx = egui::Context::default();
    let mut app = App::new(
        Session::blank_seeded(7),
        Box::new(mm_desktop::SystemDialogs),
    );
    let mut slider = 0.0f32;
    fn run(ctx: &egui::Context, app: &mut App, slider: &mut f32, events: Vec<egui::Event>) {
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen()),
                events,
                ..Default::default()
            },
            |ui| {
                // 外壳组件先渲染，并注册“对焦点感兴趣”。
                egui::Panel::top("external").show(ui, |ui| {
                    ui.add(egui::Slider::new(slider, 0.0..=1.0));
                });
                release_non_text_focus(ctx);
                egui::CentralPanel::default().show(ui, |ui| app.ui(ui));
            },
        );
        out.textures_delta.clear();
    }
    for _ in 0..3 {
        run(&ctx, &mut app, &mut slider, vec![]);
    }
    let root = root_id(&app);
    app.select(Some(&root));
    run(&ctx, &mut app, &mut slider, vec![]);
    let before = app.session().doc().live_count();

    run(&ctx, &mut app, &mut slider, vec![key(Key::Tab)]);
    run(&ctx, &mut app, &mut slider, vec![]);

    assert!(
        app.is_editing(),
        "外壳组件抢焦点后 Tab 仍应加子主题：{:?}",
        app.status()
    );
    assert_eq!(app.session().doc().live_count(), before + 1);
    assert_eq!(titles(&app).len(), 2);
}

#[test]
fn delete_removes_selected_topic() {
    let (ctx, mut app) = fresh();
    let root = root_id(&app);
    app.select(Some(&root));
    frame(&ctx, &mut app, vec![]);
    frame(&ctx, &mut app, vec![key(Key::Tab)]);
    frame(&ctx, &mut app, vec![]);
    // 提交默认标题
    frame(&ctx, &mut app, vec![key(Key::Enter)]);
    frame(&ctx, &mut app, vec![]);
    assert_eq!(titles(&app).len(), 2);

    frame(&ctx, &mut app, vec![key(Key::Delete)]);
    frame(&ctx, &mut app, vec![]);
    assert_eq!(
        titles(&app).len(),
        1,
        "Delete 应删除选中主题：{:?}",
        app.status()
    );
}

#[test]
fn undo_with_command_modifiers() {
    let (ctx, mut app) = fresh();
    let root = root_id(&app);
    app.select(Some(&root));
    frame(&ctx, &mut app, vec![]);
    frame(&ctx, &mut app, vec![key(Key::Tab)]);
    frame(&ctx, &mut app, vec![]);
    frame(&ctx, &mut app, vec![key(Key::Enter)]);
    frame(&ctx, &mut app, vec![]);
    assert_eq!(app.session().doc().live_count(), 2);

    // egui 的 consume_shortcut 按 `command` 位匹配 COMMAND 快捷键；
    // 真实后端在 Windows/Linux 上会把 command 置成与 ctrl 相同，测试事件要模拟这一点。
    let command = if cfg!(target_os = "macos") {
        Modifiers::MAC_CMD | Modifiers::COMMAND
    } else {
        Modifiers::CTRL | Modifiers::COMMAND
    };
    // 撤销（可能分两步：标题编辑 + 新增主题），多按几次回到只有中心主题。
    for _ in 0..3 {
        frame(&ctx, &mut app, vec![key_mod(Key::Z, command)]);
        frame(&ctx, &mut app, vec![]);
    }
    assert_eq!(
        app.session().doc().live_count(),
        1,
        "Ctrl/Cmd+Z 应能撤销新增：{:?}",
        app.status()
    );
}
