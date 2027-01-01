//! 思维导图：打开 / 创建 / 保存 Krono 仓库中的 `.xmind` 文档。
//!
//! 文档本体由 `mm-session` 引擎管理，这里只做 Krono 侧的打开、导航和落盘。

use super::KronoApp;
use crate::storage::vault::file_mtime_and_size;
use crate::ui::actions::MindmapAction;
use crate::ui::components::ToastKind;
use crate::ui::{NavTarget, ViewMode};
use krono_core::path::unique_vault_path;
use mm_session::Session;
use serde_json::{Map, Value, json};
use std::collections::HashSet;
use std::time::Instant;

/// 引擎命令：出错时把信息带回来。
fn run_cmd(session: &mut Session, id: &str, args: Map<String, Value>) -> Option<Value> {
    session.run(id, &args).ok()
}

fn mindmap_branch_names(lang: crate::i18n::Lang) -> [&'static str; 4] {
    match lang {
        crate::i18n::Lang::Ru => ["Идеи", "План", "Ресурсы", "Следующие шаги"],
        crate::i18n::Lang::Zh => ["想法", "计划", "资料", "下一步"],
        _ => ["Ideas", "Plan", "Resources", "Next Steps"],
    }
}

fn split_folder_and_title_local(raw: &str) -> (Option<String>, String) {
    let normalized = raw.trim().replace('\\', "/");
    match normalized.rsplit_once('/') {
        Some((folder, title)) if !folder.is_empty() && !title.is_empty() => {
            (Some(folder.to_string()), title.to_string())
        }
        _ => (None, normalized),
    }
}

impl KronoApp {
    pub(super) fn handle_mindmap_action(&mut self, action: MindmapAction) {
        match action {
            MindmapAction::SaveCurrentMindmap => {
                // 会话在内嵌编辑器里，直接让它执行保存。
                if let Some(app) = self.active_mindmap.app.as_mut() {
                    app.perform(mm_desktop::Action::Save);
                }
            }
        }
    }

    /// 打开仓库里的 `.xmind` 文件并切换到思维导图视图。
    pub(super) fn open_mindmap(&mut self, rel_path: &str) {
        if self.active_mindmap.path.as_deref() != Some(rel_path)
            && !self.ensure_flushed_or_toast()
        {
            return;
        }
        if self.view_mode == ViewMode::Mindmap {
            self.active_mindmap.flush();
        }
        let full = self.config.vault_dir.join(rel_path);
        match Session::open(&full) {
            Ok(session) => {
                self.active_mindmap = crate::ui::mindmap::MindmapState::opened(
                    session,
                    rel_path.to_string(),
                );
                self.expand_parents(rel_path);
                if self.view_mode != ViewMode::Mindmap {
                    self.input.view_anim_at = Some(Instant::now());
                }
                self.view_mode = ViewMode::Mindmap;
                self.record_nav(NavTarget::Canvas(rel_path.to_string()));
            }
            Err(e) => self.push_toast(e.to_string(), ToastKind::Error),
        }
    }

    /// 新建思维导图：中心主题用给定标题，再挂四条分支，保存后立即打开。
    pub(super) fn create_mindmap_file(&mut self, raw_path: &str, existing: &HashSet<String>) {
        let (folder, title) = split_folder_and_title_local(raw_path);
        let title = if title.trim().is_empty() {
            "未命名思维导图".to_string()
        } else {
            title
        };
        let rel_path = unique_vault_path(
            folder.as_deref(),
            &title,
            krono_core::path::VaultFileKind::Mindmap.extension(),
            existing,
        );
        let full = self.config.vault_dir.join(&rel_path);

        let mut session = Session::blank();
        let root_id = session
            .doc()
            .sheets()
            .first()
            .and_then(|sheet| session.doc().topic(sheet.root))
            .map(|topic| topic.id.clone());
        if let Some(root_id) = root_id {
            run_cmd(
                &mut session,
                "topic.setTitle",
                Map::from_iter([
                    ("topic".to_string(), json!(root_id)),
                    ("title".to_string(), json!(title)),
                ]),
            );
            for branch in mindmap_branch_names(self.config.language) {
                if let Some(created) = run_cmd(
                    &mut session,
                    "topic.addChild",
                    Map::from_iter([(
                        "parent".to_string(),
                        json!(root_id),
                    )]),
                ) {
                    if let Some(id) = created.get("id").and_then(Value::as_str) {
                        run_cmd(
                            &mut session,
                            "topic.setTitle",
                            Map::from_iter([
                                ("topic".to_string(), json!(id)),
                                ("title".to_string(), json!(branch)),
                            ]),
                        );
                    }
                }
            }
        }

        let mut save_args = Map::new();
        save_args.insert("path".into(), json!(full.to_string_lossy().to_string()));
        save_args.insert("overwrite".into(), json!(true));
        match session.run("file.saveAs", &save_args) {
            Ok(_) => {
                let (modified, size) = file_mtime_and_size(&full);
                let doc = krono_core::canvas::CanvasDoc {
                    title: title.clone(),
                    ..Default::default()
                };
                let _ = self.index.upsert_canvas(&rel_path, &doc, modified, size);
                self.open_mindmap(&rel_path);
            }
            Err(e) => self.push_toast(e.to_string(), ToastKind::Error),
        }
    }
}
