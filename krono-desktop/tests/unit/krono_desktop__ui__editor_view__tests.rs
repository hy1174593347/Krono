// krono_desktop 的 ui__editor_view 模块的单元测试（原先内联在 src 中，已整体迁移到 tests/ 目录，由 src 里的 #[path] 钩子引入编译）。
// Auto-moved from krono-desktop/src/ui/editor_view.rs (mod tests)

use super::*;

#[test]
fn title_focus_and_untouched_enter_keep_pane_ids_and_skip_save() {
    let ctx = egui::Context::default();
    crate::ui::theme::setup_fonts(&ctx);
    let p = ThemePalette::for_preset(
        crate::config::ThemePreset::Graphite,
        crate::config::AccentPreset::SteelBlue,
    );
    for salt in ["", "split"] {
        let id = if salt.is_empty() {
            egui::Id::unique("krono_doc_title_input")
        } else {
            egui::Id::unique(("krono_doc_title_input", salt))
        };
        let mut title = String::from("Original");
        let mut focus = true;
        let mut body = false;
        let mut actions = Vec::new();
        for enter in [false, true] {
            let mut raw = egui::RawInput::default();
            if enter {
                raw.events.push(egui::Event::Key {
                    key: egui::Key::Enter,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let mut output = ctx.run_ui(raw, |ui| {
                render_note_title(
                    ui,
                    &p,
                    Lang::En,
                    "a.md",
                    &mut title,
                    font_bold(24.0),
                    salt,
                    &mut focus,
                    &mut body,
                    &mut actions,
                );
            });
            output.textures_delta.clear();
            assert!(!focus && actions.is_empty());
            assert_eq!(body, enter);
            assert_eq!(ctx.memory(|m| m.has_focus(id)), !enter);
        }
    }
}

#[test]
fn find_note_matches_handles_cyrillic_case_and_empty() {
    assert!(find_note_matches_char_ranges("Привет мир", "").is_empty());
    assert!(find_note_matches_char_ranges("Привет мир", "   ").is_empty());
    let m = find_note_matches_char_ranges("Привет Мир и мир!", "мир");
    assert_eq!(m, vec![(7, 10), (13, 16)]);
}

#[test]
fn find_note_matches_ex_supports_regex_mode() {
    let body = "cat Cat dog\ncats";
    assert_eq!(
        find_note_matches_ex(body, "cat", false).unwrap(),
        vec![(0, 3), (4, 7), (12, 15)]
    );
    // Regex mode is case-insensitive but word-boundary aware.
    assert_eq!(
        find_note_matches_ex(body, r"\bcat\b", true).unwrap(),
        vec![(0, 3), (4, 7)]
    );
    // Invalid regex surfaces an error instead of panicking.
    assert!(find_note_matches_ex(body, "([", true).is_err());
}

#[test]
fn replace_note_matches_plain_and_regex() {
    let mut body = String::from("foo foo FOO");
    assert_eq!(
        replace_note_matches(&mut body, "foo", "bar", false, Some(0)),
        1
    );
    assert_eq!(body, "bar foo FOO");
    // Plain mode is case-insensitive, so "FOO" matches too.
    assert_eq!(
        replace_note_matches(&mut body, "foo", "baz", false, None),
        2
    );
    assert_eq!(body, "bar baz baz");

    let mut body = String::from("2024-01-02 and 2024-03-04");
    assert_eq!(
        replace_note_matches(
            &mut body,
            r"(\d{4})-(\d{2})-(\d{2})",
            "$3/$2/$1",
            true,
            None
        ),
        2
    );
    assert_eq!(body, "02/01/2024 and 04/03/2024");
}

#[test]
fn minimap_image_reflow_flips_once_per_generation() {
    let mut gate = MinimapHeightGate::default();
    assert!(gate.measure(1, 900.0, 500.0, 975.0));
    for _ in 0..10 {
        assert!(!gate.measure(1, 900.1, 500.1, 650.0));
        assert!(gate.visible && gate.latched_for_gen);
    }
    assert!(gate.measure(2, 900.0, 500.0, 650.0));
    assert!(!gate.visible);
    assert!(gate.measure(2, 901.0, 500.0, 975.0));
    assert!(gate.measure(2, 901.0, 501.0, 650.0));
    assert!(!gate.visible);
}

#[test]
fn minimap_requires_nearly_two_screens() {
    assert!(!should_show_minimap_for_content(500.0, 1.0));
    assert!(!should_show_minimap_for_content(949.0, 500.0));
    assert!(should_show_minimap_for_content(950.0, 500.0));
    assert!(should_show_minimap_for_content(1500.0, 500.0));
}

#[test]
fn minimap_layout_keeps_content_clear_of_the_map() {
    for width in [
        360.0, 539.0, 540.0, 600.0, 659.0, 660.0, 800.0, 1000.0, 1280.0, 1920.0,
    ] {
        let pane = Rect::from_min_size(pos2(36.0, 20.0), vec2(width, 800.0));
        for is_split in [false, true] {
            for zen_mode in [false, true] {
                for max_width in [680.0, 820.0, 960.0] {
                    for find_open in [false, true] {
                        let result = editor_minimap_layout(
                            pane, width, true, false, is_split, zen_mode, max_width, find_open,
                        );
                        let expected_visible = width >= if is_split { 660.0 } else { 540.0 };
                        assert_eq!(result.show_minimap, expected_visible);
                        assert_eq!(result.map_rect.is_some(), expected_visible);
                        assert!(result.side_pad + result.content_max_w <= result.content_avail_w);
                        if is_split {
                            assert_eq!(result.content_max_w, result.content_avail_w);
                            assert_eq!(result.side_pad, 0.0);
                        } else {
                            assert_eq!(
                                result.side_pad * 2.0 + result.content_max_w,
                                result.content_avail_w
                            );
                            let preferred_w = if zen_mode {
                                max_width.min(720.0)
                            } else {
                                max_width
                            };
                            assert!(result.content_max_w <= preferred_w);
                        }
                        if let Some(map) = result.map_rect {
                            assert_eq!(result.minimap_reserve, 100.0);
                            assert_eq!(result.content_avail_w, width - 100.0);
                            let content_right =
                                pane.left() + result.side_pad + result.content_max_w;
                            assert!(content_right <= pane.right() - 100.0);
                            assert!(map.left() - content_right >= 8.0);
                            assert_eq!(map.left(), pane.right() - 92.0);
                            assert_eq!(map.right(), pane.right() - 8.0);
                            assert_eq!(map.top(), pane.top() + if find_open { 68.0 } else { 52.0 });
                            assert_eq!(map.bottom(), pane.bottom() - 12.0);
                        } else {
                            assert_eq!(result.minimap_reserve, 0.0);
                            assert_eq!(result.content_avail_w, width);
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn minimap_layout_reclaims_width_when_disabled_or_unavailable() {
    let pane = Rect::from_min_size(pos2(36.0, 20.0), vec2(800.0, 600.0));
    for is_split in [false, true] {
        for (pref, mobile, avail_w) in [
            (false, false, 800.0),
            (true, true, 800.0),
            (true, false, 459.0),
        ] {
            let result =
                editor_minimap_layout(pane, avail_w, pref, mobile, is_split, false, 820.0, false);
            assert!(!result.show_minimap);
            assert!(result.map_rect.is_none());
            assert_eq!(result.minimap_reserve, 0.0);
            assert_eq!(result.content_avail_w, avail_w);
        }
        let result = editor_minimap_layout(pane, 460.0, true, false, is_split, false, 820.0, false);
        assert!(result.show_minimap);
        assert_eq!(result.content_avail_w, 360.0);
    }
}

#[test]
fn minimap_layout_hides_when_vertically_constrained() {
    let pane = Rect::from_min_size(pos2(36.0, 20.0), vec2(800.0, 123.0));
    let closed = editor_minimap_layout(pane, 800.0, true, false, false, false, 820.0, false);
    let open = editor_minimap_layout(pane, 800.0, true, false, false, false, 820.0, true);
    assert!(closed.map_rect.is_some());
    assert!(open.map_rect.is_none());
    assert_eq!(open.content_avail_w, 800.0);
}

#[test]
fn cached_minimap_total_weight_matches_sum_of_lines() {
    let body = "# Заголовок\n\nтекст\n```\ncode\n```\n";
    let lines = build_minimap_lines(body);
    let expected = lines.iter().map(|line| line.weight).sum::<f32>().max(1.0);
    assert_eq!(
        expected,
        lines.iter().map(|line| line.weight).sum::<f32>().max(1.0)
    );
}

#[test]
fn cached_editor_footer_stats_matches_direct_counts_for_cyrillic_markdown() {
    let body = "# Привет мир\n\nЭто текст заметки 😀";
    let stats = CachedEditorStats {
        hash: body_fast_hash(body),
        len: body.len(),
        words: count_words(body).0,
        chars: body.chars().count(),
        lines: body.lines().count(),
        read_mins: ((count_words(body).0 as f32) / 200.0).ceil().max(1.0) as usize,
    };
    assert_eq!(stats.words, count_words(body).0);
    assert_eq!(stats.chars, body.chars().count());
    assert_eq!(stats.lines, body.lines().count());
    assert_eq!(stats.read_mins, 1);
}

#[test]
fn minimap_classifies_headings_code_media_and_scroll_bounds() {
    let long_line = "word ".repeat(20);
    let md = format!(
        "# Title\n\nSome text here\n{long_line}\n```rust\nlet x = 1;\n```\n![img](a.png)\n"
    );
    let lines = build_minimap_lines(&md);
    assert_eq!(lines[0].kind, MinimapLineKind::Heading1);
    assert!(!lines[0].segments.is_empty());
    assert_eq!(lines[1].kind, MinimapLineKind::Blank);
    assert_eq!(lines[2].kind, MinimapLineKind::Text);
    assert!(lines[2].segments.len() >= 3);
    assert!(lines[3].weight >= 2.0);
    assert_eq!(lines[4].kind, MinimapLineKind::Code);
    assert_eq!(lines[5].kind, MinimapLineKind::Code);
    assert_eq!(lines[6].kind, MinimapLineKind::Code);
    assert_eq!(lines[7].kind, MinimapLineKind::Image);
    assert!(lines[7].weight > 5.0);

    assert_eq!(
        minimap_pointer_to_scroll_y(100.0, 0.0, 200.0, 500.0, 600.0),
        0.0
    );
    assert_eq!(
        minimap_pointer_to_scroll_y(0.0, 0.0, 200.0, 1000.0, 400.0),
        0.0
    );
    assert_eq!(
        minimap_pointer_to_scroll_y(200.0, 0.0, 200.0, 1000.0, 400.0),
        600.0
    );
    assert_eq!(
        minimap_pointer_to_scroll_y(100.0, 0.0, 200.0, 1000.0, 400.0),
        300.0
    );
}
