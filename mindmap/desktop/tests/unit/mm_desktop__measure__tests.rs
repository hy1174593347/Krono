// mm_desktop 的 measure 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/desktop/src/measure.rs (mod tests)

use super::*;
use crate::App;
use serde_json::json;

#[test]
fn preparing_large_batches_preserves_exact_text_sizes() {
    let ctx = egui::Context::default();
    ctx.add_font_provider(Arc::new(
        egui_system_font_provider::SystemFontProvider::new(),
    ));
    let titles: Vec<_> = (0..16_384).map(|i| format!("预算 AV {i} · 计划")).collect();
    let mut output = ctx.run_ui(Default::default(), |_| {
        let batch = Dimensions::new(&ctx);
        let serial = Dimensions::new(&ctx);
        let samples = titles
            .iter()
            .enumerate()
            .map(|(i, title)| (title.as_str(), Face::plain(12.0 + (i % 3) as f32)));
        batch.prepare_titles(&mut samples.clone());
        for (text, face) in samples
            .step_by(131)
            .chain([("新的标题", Face::plain(18.0))])
        {
            assert_eq!(
                batch.measure_face(text, &face),
                serial.measure_face(text, &face)
            );
        }
    });
    output.textures_delta.clear();
}

/// 停下来几帧之后再改一个主题，只该量改过的那一个，不能把全图文字重排一遍。
#[test]
fn an_edit_after_a_pause_measures_only_what_changed() {
    let ctx = egui::Context::default();
    ctx.add_font_provider(std::sync::Arc::new(
        egui_system_font_provider::SystemFontProvider::new(),
    ));
    let mut app = App::default();
    let root = app.root_id().unwrap_or_default();
    let add = |app: &mut App, title: String| {
        let args = json!({"parent":root,"title":title});
        assert!(
            args.as_object()
                .is_some_and(|a| app.run_for_agent("topic.addChild", a).is_ok())
        );
    };
    for i in 0..400 {
        add(&mut app, format!("主题 {i}"));
    }
    app.frames = 10;
    for frame in 0..6 {
        if frame == 5 {
            add(&mut app, "新加的".into());
        }
        let mut output = ctx.run_ui(Default::default(), |_| {
            app.refresh_layout(&ctx);
            let laid = ctx.fonts(|f| f.num_galleys_in_cache());
            assert!(laid < 50, "第 {frame} 帧排了 {laid} 段文字");
        });
        output.textures_delta.clear();
    }
}

#[test]
fn large_layout_keeps_only_dimensions_and_matches_full_reflow() {
    let ctx = egui::Context::default();
    ctx.add_font_provider(std::sync::Arc::new(
        egui_system_font_provider::SystemFontProvider::new(),
    ));
    let mut app = App::default();
    let root = app.root_id().unwrap_or_default();
    let run = |app: &mut App, id: &str, args: serde_json::Value| {
        if let Some(args) = args.as_object() {
            assert!(app.run_for_agent(id, args).is_ok())
        }
    };
    for i in 0..2100 {
        run(
            &mut app,
            "topic.addChild",
            json!({"parent":root,"title":format!("中英 AV {i}")}),
        );
    }
    app.frames = 10;
    let mut output = ctx.run_ui(Default::default(), |_| {
        app.refresh_layout(&ctx);
        assert!(ctx.fonts(|f| f.num_galleys_in_cache()) < 100);
        let sheet = &app.session.doc().sheets()[0];
        let id = app
            .session
            .doc()
            .topic(sheet.root)
            .and_then(|t| app.session.doc().topic(t.children()[10]))
            .map(|t| t.id.clone())
            .unwrap_or_default();
        assert!(!id.is_empty());
        let child = app
            .session
            .doc()
            .topic(sheet.root)
            .and_then(|t| app.session.doc().topic(t.children()[11]))
            .map(|t| t.id.clone())
            .unwrap_or_default();
        run(
            &mut app,
            "topic.addChild",
            json!({"parent":id,"title":"可移动"}),
        );
        app.refresh_layout(&ctx);
        let leaf = app
            .session
            .doc()
            .find(&id)
            .and_then(|k| app.session.doc().topic(k))
            .and_then(|t| t.children().first())
            .and_then(|&k| app.session.doc().topic(k))
            .map(|t| t.id.clone())
            .unwrap_or_default();
        for (cmd, args) in [
            ("topic.addChild", json!({"parent":leaf,"title":"移动子树"})),
            (
                "topic.setTitle",
                json!({"topic":leaf,"title":"变宽的中间一层 ABC"}),
            ),
            (
                "topic.setTitle",
                json!({"topic":child,"title":"宽度变化 123.45"}),
            ),
            ("topic.move", json!({"topic":leaf,"parent":child})),
            ("edit.undo", json!({})),
            ("topic.delete", json!({"topic":leaf})),
            ("edit.undo", json!({})),
            (
                "topic.setTitle",
                json!({"topic":root,"title":"不同宽度的标题"}),
            ),
            (
                "topic.setTitle",
                json!({"topic":root,"title":"不同宽度的文字"}),
            ),
            ("topic.setTitle", json!({"topic":id,"title":"\n跨行 👋🏼"})),
            ("edit.undo", json!({})),
            ("topic.addChild", json!({"parent":id,"title":"下层"})),
            ("topic.delete", json!({"topic":id})),
            ("edit.undo", json!({})),
            ("edit.redo", json!({})),
        ] {
            run(&mut app, cmd, args);
            app.refresh_layout(&ctx);
            let reference = mm_layout::layout_sheet(
                app.session.doc(),
                0,
                &EguiMeasurer::new(&ctx),
                &Default::default(),
            );
            assert!(reference.is_some() && app.layout == reference, "{cmd}");
        }
    });
    output.textures_delta.clear();
}
