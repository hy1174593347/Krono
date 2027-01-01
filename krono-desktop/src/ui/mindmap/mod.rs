//! 思维导图视图：直接内嵌移植过来的 Ramo（千枝）完整桌面编辑器。
//!
//! [`mm_desktop::App`] 在 Krono 的中央区域里画出自己的菜单栏、标签栏、工具栏、
//! 画布和右侧样式面板；所有编辑操作走它的菜单、快捷键和面板，
//! 文档本体仍是 `mm-session` 引擎，文件是标准的 `.xmind`（Xmind Zen / JSON）。

use eframe::egui::{self, Color32, RichText};
use mm_session::Session;
use std::path::Path;

use crate::i18n::Lang;
use crate::ui::actions::UiAction;
use crate::ui::theme::ThemePalette;

pub struct MindmapState {
    /// 内嵌的 Ramo 编辑器；`None` 表示还没有打开任何导图。
    pub app: Option<mm_desktop::App>,
    /// 仓库内相对路径。
    pub path: Option<String>,
    /// 主题和画布背景是否继续跟随 Krono 主题；用戻在思维导图
    /// 内手动改过外观或画布背景之后停止跟随。
    pub follow_host_theme: bool,
    /// 跟随同步最后一次写入的画布背景（hex），
    /// 用来区分“用戻改的”和“我们写的”。
    host_written_bg: Option<String>,
}

impl Default for MindmapState {
    fn default() -> Self {
        Self {
            app: None,
            path: None,
            follow_host_theme: true,
            host_written_bg: None,
        }
    }
}

impl MindmapState {
    /// 用已打开的引擎会话建一个内嵌编辑器。
    pub fn opened(session: Session, path: String) -> Self {
        let app = mm_desktop::App::new(session, Box::new(mm_desktop::SystemDialogs));
        Self {
            app: Some(app),
            path: Some(path),
            follow_host_theme: true,
            host_written_bg: None,
        }
    }

    /// 切换到别的文档前把未落盘的修改写回去。
    pub fn flush(&mut self) {
        if let Some(app) = &mut self.app {
            app.perform(mm_desktop::Action::Save);
        }
    }

    /// 中心主题标题，供顶部标题栏显示。
    pub fn center_title(&self) -> Option<String> {
        let app = self.app.as_ref()?;
        let doc = app.session().doc();
        let sheet = doc.sheets().first()?;
        let topic = doc.topic(sheet.root)?;
        Some(topic.title_str().to_string())
    }
}

/// 在中央区域画出内嵌编辑器；没有打开文档时显示提示。
pub fn render_mindmap_view(
    ctx: &egui::Context,
    ui: &mut egui::Ui,
    palette: &ThemePalette,
    _lang: Lang,
    _vault_dir: &Path,
    state: &mut MindmapState,
) -> Vec<UiAction> {
    // 拆字段借用：否则 `match &mut state.app` 持有 state 的可变借用，
    // 同步函数再借 state 就是二次可变借用（E0499）。
    let MindmapState {
        app,
        path: _,
        follow_host_theme,
        host_written_bg,
    } = state;
    match app {
        Some(app) => {
            sync_host_theme(app, palette, follow_host_theme, host_written_bg);
            // egui 的 Tab/方向键焦点导航：当没有任何组件有焦点时按下这些键，
            // egui 会在当帧渲染中立即把焦点交给第一个“对焦点感兴趣”的组件。
            // Krono 的外壳（标题栏、侧栏等）先于内嵌编辑器渲染，会抢先拿到焦点，
            // 于是编辑器快捷键门槛（egui_wants_keyboard_input）把 Tab、Enter、
            // Delete、方向键等普通快捷键全部挡掉。焦点若不在真正的文本输入上，
            // 先释放它，让思维导图编辑器自己处理键盘。
            // 注意：load_state 内部拿写锁（ctx.data_mut），不能嵌在
            // ctx.memory 的读锁闭包里（read→write 重入会死锁），
            // 所以先用短读锁取出 focused id，再到锁外查询状态。
            let focused = ctx.memory(|m| m.focused());
            let keep_focus = focused
                .is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some());
            if !keep_focus && ctx.egui_wants_keyboard_input() {
                ctx.memory_mut(|m| {
                    if let Some(focused) = m.focused() {
                        m.surrender_focus(focused);
                    }
                });
            }
            app.ui(ui);
        }
        None => {
            let height = ui.available_height();
            ui.vertical_centered(|ui| {
                ui.add_space((height * 0.4).max(40.0));
                ui.label(
                    RichText::new(
                        "在左侧文件树双击 .xmind 文件打开思维导图，\n或用新建对话框的“思维导图”预设创建。",
                    )
                    .color(Color32::GRAY)
                    .size(14.0),
                );
            });
        }
    }
    Vec::new()
}

/// 思维导图的主题和画布背景跟随 Krono 主题：
/// Krono 深色→思维导图深色，浅色→浅色。用戻在思维导图内
/// 手动改过外观（pref.appearance 不再是 auto）或画布背景之后，
/// 不再跟随 Krono 的变化。
fn sync_host_theme(
    app: &mut mm_desktop::App,
    palette: &ThemePalette,
    follow: &mut bool,
    written: &mut Option<String>,
) {
    // 用戻手动改过思维导图外观（dark/default）→ 停止跟随。
    if *follow && app.session().appearance() != "auto" {
        *follow = false;
    }
    if !*follow {
        app.host_theme = None;
        return;
    }
    app.host_theme = Some(palette.is_dark);
    let desired = format!(
        "#{:02X}{:02X}{:02X}",
        palette.bg_canvas.r(),
        palette.bg_canvas.g(),
        palette.bg_canvas.b()
    );
    // 布局是上帧算的；首帧还没有布局时跳过，下帧再同步。
    let Some(layout) = app.layout() else { return };
    let current = layout.background.to_hex();
    // 背景不再是我们上次写的值 → 用戻（或配色方案）改过 → 停止跟随。
    if let Some(prev) = written.as_deref() {
        if current != prev {
            *follow = false;
            return;
        }
    }
    // 跟随目标和当前不一致（刚打开，或 Krono 切了主题）→ 写入。
    if current != desired {
        app.set_host_background(&desired);
        *written = Some(desired);
    }
}


#[cfg(test)]
mod embedded_tests {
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
                screen_rect: Some(Rect::from_min_size(
                    Pos2::ZERO,
                    Vec2::new(1400.0, 900.0),
                )),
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
}
