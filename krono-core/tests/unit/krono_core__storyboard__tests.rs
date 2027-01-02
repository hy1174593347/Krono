// krono_core 的 storyboard 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-core/src/storyboard.rs (mod tests)

use super::*;

fn clean_fixture() -> StoryboardDoc {
    let mut doc = StoryboardDoc::from_template("Сценарий", StoryboardTemplate::ShortsReels, true);
    doc.md_preamble = "    пример".into();
    doc.linked_md_path = Some("script.md".into());
    doc.linked_md_sha = Some("md".into());
    doc.linked_sb_content_sha = Some("sb".into());
    for (i, scene) in doc.scenes.iter_mut().enumerate() {
        scene.act = "I".into();
        scene.status = SceneStatus::Filmed;
        scene.auto_duration = false;
        scene.duration_sec = 30;
        scene.speech = format!("Речь {i}");
        scene.shots[0].image_path = Some(format!("{i}.png"));
        scene.shots[0].done = true;
        scene.shots[0].note = "private".into();
    }
    doc
}

#[test]
fn clean_markdown_has_no_html_comments_timecodes_or_shots() {
    let doc = clean_fixture();
    let md = to_clean_markdown(&doc);
    assert!(md.starts_with("# Сценарий\n\n    пример\n\n## 0–3 сек Хук\n\nРечь 0\n"));
    for marker in ["<!--", "00:00", "- [", "private", ".png"] {
        assert!(!md.contains(marker));
    }
    assert!(!is_v1_editable_markdown(&md));
    assert!(is_v1_editable_markdown(&to_editable_markdown(&doc)));
    assert!(is_v1_editable_markdown("<!-- sc:sc_1 -->"));
}

#[test]
fn clean_markdown_roundtrip_preserves_shots_images_and_metadata() {
    let mut doc = clean_fixture();
    let md = to_clean_markdown(&doc).replace("Речь 1", "    код\n\n- [[link]]");
    let patched = apply_clean_markdown_patch(&doc, &md, false).unwrap();
    doc.scenes[1].speech = "    код\n\n- [[link]]".into();
    assert_eq!(patched, doc);
}

#[test]
fn clean_markdown_renaming_scene_preserves_identity_and_images() {
    let mut doc = clean_fixture();
    let md = to_clean_markdown(&doc)
        .replace("Суть", "План")
        .replace("Речь 1", "new");
    let patched = apply_clean_markdown_patch(&doc, &md, false).unwrap();
    doc.scenes[1].title = "План".into();
    doc.scenes[1].speech = "new".into();
    assert_eq!(patched, doc);
}

#[test]
fn clean_markdown_inserting_scene_in_middle_preserves_neighbors_and_assigns_fresh_id() {
    let mut doc = clean_fixture();
    let md = to_clean_markdown(&doc).replace("## Суть", "## New\n\nbody\n\n## Суть");
    let patched = apply_clean_markdown_patch(&doc, &md, false).unwrap();
    doc.scenes.insert(
        1,
        Scene {
            id: doc.next_scene_id(),
            title: "New".into(),
            speech: "body".into(),
            ..Default::default()
        },
    );
    assert_eq!(patched, doc);
}

#[test]
fn clean_markdown_duplicate_scene_titles_stay_deterministic_without_swapping_shots() {
    let mut doc = clean_fixture();
    doc.scenes[0].title = "Суть".into();
    let md = to_clean_markdown(&doc).replace("Речь 0", "Речь 1");
    let patched = apply_clean_markdown_patch(&doc, &md, false).unwrap();
    doc.scenes[0].speech = "Речь 1".into();
    assert_eq!(patched, doc);
}

#[test]
fn clean_markdown_reordered_renames_follow_speech() {
    let mut doc = clean_fixture();
    let md = "## New\nРечь 2\n## Суть\nРечь 1\n## Other\nРечь 0";
    let patched = apply_clean_markdown_patch(&doc, md, false).unwrap();
    doc.scenes.swap(0, 2);
    doc.scenes[0].title = "New".into();
    doc.scenes[2].title = "Other".into();
    assert_eq!(patched.scenes, doc.scenes);
}

#[test]
fn clean_markdown_fenced_code_headings_do_not_split_scenes() {
    let mut doc = clean_fixture();
    doc.md_preamble = "~~~\n# code\n## code\n~~~~".into();
    doc.scenes[0].speech = "````md\n```\n~~~\n## code\n````\n    ## indented".into();
    assert_eq!(
        apply_clean_markdown_patch(&doc, &to_clean_markdown(&doc), false).unwrap(),
        doc
    );
}

#[test]
fn clean_markdown_protects_media_on_drop_unless_allowed() {
    let doc = clean_fixture();
    let md = "## Суть\nРечь 1";
    assert_eq!(
        apply_clean_markdown_patch(&doc, md, false),
        Err(CleanMarkdownPatchError::WouldDropScenesWithMedia {
            dropped_titles: vec![doc.scenes[0].title.clone(), doc.scenes[2].title.clone()]
        })
    );
    assert_eq!(
        apply_clean_markdown_patch(&doc, md, true).unwrap().scenes,
        doc.scenes[1..2]
    );
}

#[test]
fn clean_markdown_empty_and_missing_headings_fail_safely() {
    let mut doc = clean_fixture();
    assert_eq!(
        apply_clean_markdown_patch(&doc, " \n", true),
        Err(CleanMarkdownPatchError::EmptyDocument)
    );
    assert_eq!(
        apply_clean_markdown_patch(&doc, "# New\nbody", true),
        Err(CleanMarkdownPatchError::MissingHeadingsWouldCollapseScenes)
    );
    doc.scenes.truncate(1);
    let patched = apply_clean_markdown_patch(&doc, "body", false).unwrap();
    doc.scenes[0].speech = "body".into();
    assert_eq!(patched, doc);
}

#[test]
fn clean_markdown_projection_spans_match_exact_char_slices() {
    let mut doc = clean_fixture();
    doc.scenes[0].speech.push_str(" 🎥\n");
    doc.scenes[1].speech.clear();
    doc.scenes[1].title.clear();
    let projection = project_clean_markdown(&doc);
    let chars: Vec<_> = projection.markdown.chars().collect();
    assert_eq!(projection.spans.len(), doc.scenes.len());
    for (span, scene) in projection.spans.iter().zip(&doc.scenes) {
        assert_eq!(span.scene_id, scene.id);
        assert_eq!(
            chars[span.heading_char_start..span.heading_char_end]
                .iter()
                .collect::<String>(),
            format!("## {}", scene.title)
        );
        assert_eq!(
            chars[span.body_char_start..span.body_char_end]
                .iter()
                .collect::<String>(),
            scene.speech
        );
        if scene.speech.is_empty() {
            assert_eq!(span.body_char_start, span.heading_char_end + 1);
        }
    }
}

#[test]
fn templates_and_legacy() {
    let old = StoryboardDoc::parse(r#"{"scenes":[{"shots":[{}]}]}"#, "X").unwrap();
    assert_eq!(old.schema_version, 1);
    assert_eq!(old.brief, StoryboardBrief::default());
    assert_eq!(old.linked_md_path, None);
    assert_eq!(old.scenes[0].status, SceneStatus::Draft);
    assert_eq!(shot_completion_counts(&old), (0, 1));
    for ru in [true, false] {
        for t in StoryboardTemplate::ALL {
            let mut d = StoryboardDoc::from_template("Test", t, ru);
            assert!(!d.scenes.is_empty());
            assert_eq!(
                d.scenes.iter().map(|s| &s.id).collect::<HashSet<_>>().len(),
                d.scenes.len()
            );
            let list = collect_shot_list(&d, None, false);
            assert_eq!(
                list.iter()
                    .map(|s| &s.shot_id)
                    .collect::<HashSet<_>>()
                    .len(),
                list.len()
            );
            let md = to_editable_markdown(&d);
            assert_eq!(apply_editable_markdown(&mut d, &md), Ok(false));
            assert_eq!(
                apply_editable_markdown(&mut d, &md.replace('\n', "\r\n")),
                Ok(false)
            );
        }
    }
}
#[test]
fn commentless_rename_and_invalid_tags() {
    let mut doc = StoryboardDoc::new("Old", false);
    let scene = &mut doc.scenes[0];
    scene.act = "Act II".into();
    scene.status = SceneStatus::ALL[1];
    scene.auto_duration = false;
    scene.duration_sec = 31;
    scene.shots[0].image_path = Some("frame.png".into());
    let mut expected = scene.clone();
    expected.title = "Renamed".into();
    apply_editable_markdown(&mut doc, "## Renamed\n- **[A-roll]**").unwrap();
    assert_eq!(doc.scenes[0], expected);
    let before = doc.clone();
    for bad in [
        "## A <!-- sc:a -->\n## B <!-- sc:a -->",
        "## A\n- **[SFX]** <!-- sh:a -->\n- **[SFX]** <!-- sh:a -->",
        "## A\n- **[A-roll",
        "## A\n* [x] **[unknown]**",
    ] {
        assert!(apply_editable_markdown(&mut doc, bad).is_err());
        assert_eq!(doc, before);
    }
    apply_editable_markdown(&mut doc, "## Inserted\n## Renamed\n- **[A-roll]**").unwrap();
    assert_eq!(doc.scenes[1], expected);
}

#[test]
fn preamble_roundtrip_and_stamps() {
    let mut doc = StoryboardDoc::new("Title", false);
    let text = "Intro [[Link]]\n\nSecond\n\n- one\n- two";
    let md = to_editable_markdown(&doc).replacen("## ", &format!("{text}\n\n## "), 1);
    assert_eq!(apply_editable_markdown(&mut doc, &md), Ok(true));
    assert_eq!(doc.md_preamble, text);
    assert!(doc.search_text().contains(text));
    assert_eq!(to_editable_markdown(&doc), md);
    assert_eq!(apply_editable_markdown(&mut doc, &md), Ok(false));
    let content = storyboard_content_json(&doc).unwrap();
    doc.linked_md_sha = Some("md".into());
    doc.linked_sb_content_sha = Some("sb".into());
    assert_eq!(storyboard_content_json(&doc).unwrap(), content);
    apply_editable_markdown(&mut doc, "plain").unwrap();
    assert!(doc.md_preamble.is_empty());
    assert_eq!(doc.scenes[0].speech, "plain");
}

#[test]
fn markdown_wpm_limits() {
    for (rate, expected) in [(0, DEFAULT_WPM), (1, 60), (150, 150), (300, 240)] {
        assert_eq!(clamp_wpm(rate), expected);
        let mut doc = StoryboardDoc::default();
        apply_editable_markdown(&mut doc, &format!("<!-- krono-script: v1 | wpm:{rate} -->"))
            .unwrap();
        assert_eq!(doc.wpm, expected);
    }
}

#[test]
fn edit_script() {
    let mut d = StoryboardDoc::new("Old", false);
    let sc = &mut d.scenes[0];
    sc.act = "One --> | Two".into();
    sc.auto_duration = false;
    sc.duration_sec = 25;
    sc.shots[0].image_path = Some("image".into());
    sc.speech = "Before\n\n```\n## Literal\n- **[SFX]** sound\n```".into();
    let md = to_editable_markdown(&d)
        .replace("Old", "New")
        .replace("Scene 1", "Intro")
        .replace(
            "[ ] **[A-roll]**",
            "[X] **[B-roll]** [[Мир|Alias]] *(cam: CU · audio: VO)*",
        )
        .replace("Before", "[[Note]] [[Мир]]");
    assert_eq!(apply_editable_markdown(&mut d, &md), Ok(true));
    assert_eq!(apply_editable_markdown(&mut d, &md), Ok(false));
    assert_eq!(apply_editable_markdown(&mut d, ""), Ok(false));
    assert_eq!(d.title, "New");
    assert_eq!(d.scenes.len(), 1);
    let s = &d.scenes[0];
    assert_eq!(s.id, "sc_1");
    assert_eq!(s.title, "Intro");
    assert_eq!(s.act, "One --> | Two");
    assert!(!s.auto_duration);
    assert_eq!(s.duration_sec, 25);
    let sh = &s.shots[0];
    assert_eq!(sh.id, "sh_1");
    assert_eq!(sh.image_path.as_deref(), Some("image"));
    assert_eq!(sh.note, "[[Мир|Alias]]");
    assert_eq!(sh.camera, "CU");
    assert_eq!(sh.audio, "VO");
    assert_eq!(extract_scene_wikilinks(s), ["Note", "Мир"]);
    assert_eq!(shot_completion_counts(&d), (1, 1));
    assert!(collect_shot_list(&d, None, true).is_empty());
    assert_eq!(
        collect_shot_list(&d, Some(ShotKind::BRoll), false)[0].timecode,
        (0, 25)
    );
    apply_editable_markdown(
        &mut d,
        "## Intro\n- **[ARoll]** Edited\n## New Scene\n- **[B-roll]** New shot",
    )
    .unwrap();
    assert_ne!(d.scenes[0].id, d.scenes[1].id);
    assert_ne!(d.scenes[0].shots[0].id, d.scenes[1].shots[0].id);
    assert!(d.scenes[0].shots[0].done);
    assert_eq!(d.scenes[0].shots[0].image_path.as_deref(), Some("image"));
}
#[test]
fn estimate_duration_handles_empty_cyrillic_latin_and_zero_wpm() {
    assert_eq!(estimate_duration_sec("", 130), 0);
    assert_eq!(estimate_duration_sec("   \n\t ", 130), 0);

    // 13 words at 130 WPM -> 6 seconds
    let ru = "Привет это тестовый сценарий для проверки расчёта времени речи по словам сейчас тут";
    assert_eq!(ru.split_whitespace().count(), 13);
    assert_eq!(estimate_duration_sec(ru, 130), 6);

    let en = "Hello this is a sample script line to check word timing calculation now here";
    assert_eq!(en.split_whitespace().count(), 14);
    assert_eq!(estimate_duration_sec(en, 130), 7);

    // wpm == 0 must not panic and must fallback to DEFAULT_WPM (130)
    assert_eq!(estimate_duration_sec(ru, 0), 6);
}

#[test]
fn compute_timecodes_and_total_duration_mix_auto_and_manual() {
    let doc = StoryboardDoc {
        title: "Test".into(),
        wpm: 120, // 2 words per second
        scenes: vec![
            Scene {
                id: "sc_1".into(),
                title: "Hook".into(),
                duration_sec: 99,
                auto_duration: true,
                shots: vec![],
                speech: "one two three four".into(), // 4 words @ 120 wpm = 2s
                ..Scene::default()
            },
            Scene {
                id: "sc_2".into(),
                title: "Pause".into(),
                duration_sec: 15,
                auto_duration: false,
                shots: vec![],
                speech: "ignored".into(),
                ..Scene::default()
            },
        ],
        ..StoryboardDoc::default()
    };
    assert_eq!(compute_timecodes(&doc), vec![(0, 2), (2, 17)]);
    assert_eq!(total_duration_sec(&doc), 17);
}

#[test]
fn export_to_markdown_includes_timecodes_shots_and_speech() {
    let doc = StoryboardDoc {
        title: "Ролик 1".into(),
        wpm: 120,
        scenes: vec![Scene {
            id: "sc_1".into(),
            title: "Интро".into(),
            duration_sec: 10,
            auto_duration: false,
            shots: vec![
                Shot {
                    id: "sh_1".into(),
                    kind: ShotKind::ARoll,
                    note: "Ведущий в кадре".into(),
                    image_path: None,
                    ..Shot::default()
                },
                Shot {
                    id: "sh_2".into(),
                    kind: ShotKind::Sfx,
                    note: "Свист".into(),
                    image_path: None,
                    ..Shot::default()
                },
            ],
            speech: "Всем привет!".into(),
            ..Scene::default()
        }],
        ..StoryboardDoc::default()
    };
    let md = export_to_markdown(&doc);
    assert!(md.contains("# Ролик 1"));
    assert!(md.contains("## 0:00 – 0:10 · Интро"));
    assert!(md.contains("- **[A-roll]** Ведущий в кадре"));
    assert!(md.contains("- **[SFX]** Свист"));
    assert!(md.contains("Всем привет!"));
}

#[test]
fn json_round_trip_and_backward_compatibility() {
    let doc = StoryboardDoc::new("Выпуск 5", true);
    let raw = doc.serialize_pretty().unwrap();
    let parsed = StoryboardDoc::parse(&raw, "fallback").unwrap();
    assert_eq!(parsed, doc);

    // Minimal legacy payload missing optional fields
    let minimal = r#"{
            "scenes": [
                { "title": "Intro" }
            ]
        }"#;
    let compat = StoryboardDoc::parse(minimal, "Fallback Title").unwrap();
    assert_eq!(compat.title, "Fallback Title");
    assert_eq!(compat.wpm, DEFAULT_WPM);
    assert_eq!(compat.scenes.len(), 1);
    assert!(compat.scenes[0].auto_duration);
    assert_eq!(compat.scenes[0].id, "sc_2");
    assert!(compat.scenes[0].shots.is_empty());
    assert!(compat.scenes[0].speech.is_empty());
}

#[test]
fn parse_assigns_unique_scene_and_shot_ids_without_collisions() {
    let raw = r#"{
            "scenes": [
                { "id": "sc_2", "title": "First", "shots": [{ "id": "sh_1", "kind": "a_roll" }, { "kind": "b_roll" }] },
                { "title": "Second", "shots": [{ "kind": "b_roll" }] }
            ]
        }"#;
    let doc = StoryboardDoc::parse(raw, "SB").unwrap();
    let sc_ids: std::collections::HashSet<_> = doc.scenes.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(sc_ids.len(), 2, "duplicate scene ids: {:?}", doc.scenes);
    let sh_ids: std::collections::HashSet<_> = doc
        .scenes
        .iter()
        .flat_map(|s| s.shots.iter().map(|sh| sh.id.as_str()))
        .collect();
    assert_eq!(sh_ids.len(), 3, "duplicate shot ids: {:?}", doc.scenes);
}

#[test]
fn orphaned_sh_marker_and_indented_preamble_code_block_are_safe() {
    let mut doc = StoryboardDoc::new("Code Preamble", false);
    doc.scenes[0].shots[0].image_path = Some("assets/keep.png".into());
    let md = to_editable_markdown(&doc);

    // Damaging the opening `**[` while leaving `<!-- sh:... -->` (at end OR followed by text) must reject instead of turning shot into prose.
    let broken_open = md.replacen("- [ ] **[A-roll]**", "- [ ] [A-roll]**", 1);
    assert!(apply_editable_markdown(&mut doc.clone(), &broken_open).is_err());
    let broken_trailing = broken_open
        .lines()
        .map(|l| {
            if l.contains("<!-- sh:") {
                format!("{l} trailing text")
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(apply_editable_markdown(&mut doc.clone(), &broken_trailing).is_err());

    // Indented code block at the very start of preamble must preserve leading 4-space indentation.
    let indented_preamble = "    let code = 42;\n    assert_eq!(code, 42);\n\nIntro note";
    let with_pre = md.replacen("\n## ", &format!("\n{indented_preamble}\n\n## "), 1);
    assert_eq!(apply_editable_markdown(&mut doc, &with_pre), Ok(true));
    assert_eq!(doc.md_preamble, indented_preamble);
    let emitted = to_editable_markdown(&doc);
    assert!(
        emitted.contains("\n    let code = 42;\n    assert_eq!(code, 42);\n"),
        "lost indentation in emitted preamble:\n{emitted}"
    );
    assert_eq!(apply_editable_markdown(&mut doc, &emitted), Ok(false));
}
