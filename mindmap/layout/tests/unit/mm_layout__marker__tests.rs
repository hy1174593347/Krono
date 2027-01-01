// Auto-moved from mindmap/layout/src/marker.rs (mod tests)

use super::{Prim, marker_art};

/// 内置标记表里的每个标记都有自己的画法，不画占位圆圈；
/// 图形都落在标记方格里，多边形不退化。
#[test]
fn every_builtin_marker_has_its_own_art() {
    let ids = [
        "smiley-laugh",
        "smiley-smile",
        "smiley-cry",
        "smiley-surprise",
        "smiley-boring",
        "smiley-angry",
        "smiley-embarrass",
        "smiley-think",
        "smiley-love",
        "smiley-sad",
        "smiley-cry-laugh",
        "smiley-adore",
        "smiley-devil",
        "smiley-upset",
        "arrow-left",
        "arrow-right",
        "arrow-up",
        "arrow-down",
        "arrow-left-right",
        "arrow-up-down",
        "arrow-refresh",
        "arrow-up-right",
        "arrow-down-right",
        "arrow-down-left",
        "arrow-up-left",
        "c_symbol_quote",
        "c_symbol_apostrophe",
        "symbol-question",
        "symbol-attention",
        "symbol-pause",
        "symbol-wrong",
        "symbol-about",
        "symbol-plus",
        "symbol-minus",
        "symbol-divide",
        "symbol-equality",
        "symbol-right",
        "symbol-code",
        "symbol-not-equality",
        "c_symbol_broken_heart",
        "c_symbol_contact",
        "symbol-no-entry",
        "symbol-notice",
        "symbol-rss",
        "symbol_forward",
        "symbol-share",
        "symbol-comment",
        "c_symbol_heart",
        "c_symbol_like",
        "c_symbol_dislike",
        "symbol-pin",
        "symbol-idea",
        "symbol-lightning",
        "c_symbol_hourglass",
        "c_symbol_telephone",
        "c_symbol_pen",
        "c_symbol_music",
        "symbol-entertainment",
        "symbol-100",
        "c_symbol_flight",
        "symbol-run",
        "symbol-exclam",
        "symbol-info",
        "c_simbol-plus",
        "c_simbol-minus",
        "c_simbol-question",
        "c_simbol-info",
        "c_simbol-wrong",
        "c_simbol-right",
        "c_simbol-pause",
        "c_symbol_drink",
        "c_symbol_line_graph",
        "c_symbol_medals",
        "c_symbol_thermometer",
        "c_symbol_money",
        "c_symbol_bar_chart",
        "c_simbol-exclam",
        "c_symbol_pie_chart",
        "c_symbol_shopping_cart",
        "c_symbol_exercise",
        "c_symbol_trophy",
        "symbol-unlock",
        "c_symbol_lock",
        "symbol-diamond",
        "week-sun",
        "week-mon",
        "week-tue",
        "week-wed",
        "week-thu",
        "week-fri",
        "week-sat",
        "half-star-green",
        "half-star-red",
        "half-star-yellow",
        "half-star-purple",
        "half-star-blue",
        "half-star-gray",
    ];
    let inside = |p: (f32, f32)| (-0.01..=1.01).contains(&p.0) && (-0.01..=1.01).contains(&p.1);
    for id in ids {
        let art = marker_art(id);
        assert!(!art.placeholder, "{id} 还是占位图形");
        assert!(art.prims.len() >= 2, "{id} 没有画东西");
        for prim in &art.prims {
            match prim {
                Prim::Polygon { points, .. } => {
                    assert!(points.len() >= 3, "{id} 有退化的多边形");
                    assert!(points.iter().all(|p| inside(*p)), "{id} 画出了方格");
                }
                Prim::Line { from, to, .. } => {
                    assert!(inside(*from) && inside(*to), "{id} 画出了方格");
                }
                Prim::Circle { center, radius, .. } => {
                    assert!(inside(*center) && *radius <= 0.5, "{id} 画出了方格");
                }
                Prim::Text { .. } => {}
            }
        }
    }
    assert!(marker_art("no-such-marker").placeholder);
}
