// krono_desktop 的 i18n 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/i18n.rs (mod tests)

use super::*;

#[test]
fn all_strings_are_populated_and_localized() {
    let ru = serde_json::to_value(strings(Lang::Ru)).unwrap();
    let en = serde_json::to_value(strings(Lang::En)).unwrap();
    let zh = serde_json::to_value(strings(Lang::Zh)).unwrap();
    for (key, value) in ru.as_object().unwrap() {
        if let Some(labels) = value.as_array() {
            let translations = en[key].as_array().unwrap();
            let zh_labels = zh[key].as_array().unwrap();
            assert_eq!(labels.len(), translations.len());
            assert_eq!(labels.len(), zh_labels.len());
            assert!(!labels.is_empty());
            for ((ru, en), zh) in labels.iter().zip(translations).zip(zh_labels) {
                let r = ru.as_str().unwrap();
                let e = en.as_str().unwrap();
                let z = zh.as_str().unwrap();
                assert_ne!(r, e, "untranslated: {key}");
                assert!(
                    r.chars().any(|c| matches!(c, 'А'..='я' | 'ё' | 'Ё')),
                    "missing Russian: {key}"
                );
                assert!(
                    e.chars().any(|c| c.is_ascii_alphabetic()),
                    "missing English: {key}"
                );
                assert!(!z.trim().is_empty(), "empty Chinese: {key}");
            }
            continue;
        }
        let r = value.as_str().unwrap().trim();
        let e = en[key].as_str().unwrap().trim();
        let z = zh[key].as_str().unwrap().trim();
        assert!(
            !r.is_empty() && !e.is_empty() && !z.is_empty(),
            "empty translation: {key}"
        );
        // Preset names, GitHub examples and film/English notation are shared.
        if matches!(
            key.as_str(),
            "app_name"
                | "surface_glass"
                | "theme_graphite"
                | "theme_obsidian"
                | "theme_everforest"
                | "theme_espresso"
                | "theme_chronos"
                | "theme_paper"
                | "theme_sand"
                | "theme_nordic_mist"
                | "theme_sage_paper"
                | "theme_athena_marble"
                | "theme_nordic_night"
                | "theme_monochrome_ink"
                | "gh_repo_hint"
                | "gh_token_label"
                | "gh_token_hint"
                | "sb_shot_aroll"
                | "sb_shot_broll"
                | "sb_shot_sfx"
                | "eng_sort_alpha"
                | "sort_az_short"
                | "sort_za_short"
                | "git_panel_title"
                | "sb_module_git"
                | "git_pull_btn"
                | "git_push_btn"
        ) {
            continue;
        }
        assert_ne!(r, e, "untranslated: {key}");
        assert_ne!(z, e, "untranslated Chinese: {key}");
        assert!(
            r.chars().any(|c| matches!(c, 'А'..='я' | 'ё' | 'Ё')),
            "missing Russian: {key}"
        );
        assert!(
            e.chars().any(|c| c.is_ascii_alphabetic()),
            "missing English: {key}"
        );
    }
}

#[test]
fn toast_messages_are_populated_and_localized() {
    let ru = strings(Lang::Ru);
    let en = strings(Lang::En);
    let zh = strings(Lang::Zh);
    for (ru, en, zh) in [
        (
            ru.toast_encrypted_locked_save,
            en.toast_encrypted_locked_save,
            zh.toast_encrypted_locked_save,
        ),
        (
            ru.toast_close_blocked_unsaved,
            en.toast_close_blocked_unsaved,
            zh.toast_close_blocked_unsaved,
        ),
        (
            ru.toast_action_blocked_unsaved,
            en.toast_action_blocked_unsaved,
            zh.toast_action_blocked_unsaved,
        ),
        (
            ru.toast_vault_switch_sync_busy,
            en.toast_vault_switch_sync_busy,
            zh.toast_vault_switch_sync_busy,
        ),
        (
            ru.toast_sync_bg_failed_status,
            en.toast_sync_bg_failed_status,
            zh.toast_sync_bg_failed_status,
        ),
        (
            ru.sync_index_updating_status,
            en.sync_index_updating_status,
            zh.sync_index_updating_status,
        ),
        (
            ru.sync_index_updating_short,
            en.sync_index_updating_short,
            zh.sync_index_updating_short,
        ),
        (
            ru.toast_sync_db_read_failed,
            en.toast_sync_db_read_failed,
            zh.toast_sync_db_read_failed,
        ),
        (
            ru.toast_details_hint,
            en.toast_details_hint,
            zh.toast_details_hint,
        ),
    ] {
        assert!(!ru.trim().is_empty());
        assert!(!en.trim().is_empty());
        assert!(!zh.trim().is_empty());
        assert_ne!(ru, en);
        assert_ne!(zh, en);
    }
}
