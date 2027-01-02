// mm_style 的 decide 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/style/src/decide.rs (mod tests)

use super::*;

fn decision(weights: &[f64], scores: &[&[f64]]) -> Decision {
    let mut doc = Document::default();
    Decision {
        criteria: weights
            .iter()
            .enumerate()
            .map(|(i, &weight)| Criterion {
                id: format!("c{i}"),
                name: String::new(),
                weight,
            })
            .collect(),
        choices: scores
            .iter()
            .enumerate()
            .map(|(i, row)| Choice {
                topic: doc
                    .create(mm_model::Topic::new(format!("t{i}"), None))
                    .unwrap(),
                scores: row.iter().map(|&s| (s >= 0.0).then_some(s)).collect(),
            })
            .collect(),
    }
}

#[test]
fn weights_decide_and_the_nearest_flip_is_reported() {
    // 甲便宜，乙好用；看重好用多一点，乙赢。
    let d = decision(&[4.0, 6.0], &[&[5.0, 2.0], &[2.0, 5.0]]);
    assert_eq!(d.totals().unwrap(), [3.2, 3.8]);
    assert_eq!(d.winners(), [1]);
    let flips = d.flips();
    // 6 是平手，不算换人；7 才换。
    assert_eq!((flips[0].criterion, flips[0].weight), (0, 7.0));
    assert_eq!(flips[0].winner, d.choices[0].topic);
    assert_eq!((flips[1].criterion, flips[1].weight), (1, 3.0));
}

#[test]
fn ties_blanks_and_zero_weights_never_invent_a_winner() {
    let tie = decision(&[5.0], &[&[3.0], &[3.0]]);
    assert_eq!(tie.winners(), [0, 1]);
    assert!(tie.flips().is_empty());
    let blank = decision(&[5.0], &[&[-1.0], &[-1.0]]);
    assert!(blank.winners().is_empty());
    assert_eq!(blank.missing(), 2);
    assert!(decision(&[0.0], &[&[3.0]]).winners().is_empty());
    // 处处都强的，怎么改也不会输。
    assert!(
        decision(&[5.0, 5.0], &[&[5.0, 5.0], &[1.0, 1.0]])
            .flips()
            .is_empty()
    );
}
