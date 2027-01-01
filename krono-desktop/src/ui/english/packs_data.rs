use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Clone, Debug, Deserialize)]
pub struct PackWord {
    pub en: String,
    pub ru: String,
    #[serde(default)]
    pub zh: String,
    pub example_en: String,
    pub example_ru: String,
    #[serde(default)]
    pub example_zh: String,
    pub tag: String,
}

#[derive(Clone, Debug)]
pub struct VocabPack {
    pub id: &'static str,
    pub title_ru: &'static str,
    pub title_en: &'static str,
    pub title_zh: &'static str,
    pub desc_ru: &'static str,
    pub desc_en: &'static str,
    pub desc_zh: &'static str,
    pub words: Vec<PackWord>,
}

static PACKS_CACHE: OnceLock<Vec<VocabPack>> = OnceLock::new();

/// One built-in pack source spec: (id, ru title, en title, zh title,
/// ru description, en description, zh description, embedded JSON).
type PackSpec = (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
);

pub fn built_in_packs() -> &'static [VocabPack] {
    PACKS_CACHE.get_or_init(|| {
        let specs: [PackSpec; 5] = [
            (
                "core_100",
                "Топ-100 базовых слов",
                "Top 100 Core Words",
                "核心基础 100 词",
                "Самые частые глаголы, существительные и прилагательные уровня A1.",
                "Most frequent A1 verbs, nouns, and adjectives.",
                "A1 级最常用的动词、名词和形容词。",
                include_str!("../../../assets/english/01_core_100.json"),
            ),
            (
                "core_300",
                "База 101–300",
                "Core 101–300",
                "核心 101–300",
                "Повседневные действия, дом, город и базовые наречия.",
                "Everyday actions, home, city, and common adverbs.",
                "日常动作、家居、城市与常用副词。",
                include_str!("../../../assets/english/02_core_300.json"),
            ),
            (
                "core_500",
                "База 301–500",
                "Core 301–500",
                "核心 301–500",
                "Путешествия, быт, общение и полезные глаголы.",
                "Travel, daily life, communication, and useful verbs.",
                "旅行、日常生活、交流与实用动词。",
                include_str!("../../../assets/english/03_core_500.json"),
            ),
            (
                "core_800",
                "База 501–800",
                "Core 501–800",
                "核心 501–800",
                "Расширенный словарь A2: абстрактные понятия, работа, природа и связки.",
                "Extended A2 vocabulary: work, nature, feelings, and connectors.",
                "A2 扩展词汇：工作、自然、情感与连接词。",
                include_str!("../../../assets/english/04_core_800.json"),
            ),
            (
                "phrases_200",
                "200 живых фраз и предложений",
                "200 Everyday Phrases",
                "200 句地道常用语",
                "Готовые выражения для диалога, поездок, кафе, реакций и вежливости.",
                "Ready-to-use phrases for conversation, travel, cafes, and reactions.",
                "对话、旅行、咖啡馆、反应与礼貌用语的现成表达。",
                include_str!("../../../assets/english/05_phrases_200.json"),
            ),
        ];

        specs
            .into_iter()
            .map(
                |(id, title_ru, title_en, title_zh, desc_ru, desc_en, desc_zh, raw)| VocabPack {
                    id,
                    title_ru,
                    title_en,
                    title_zh,
                    desc_ru,
                    desc_en,
                    desc_zh,
                    words: serde_json::from_str(raw).unwrap_or_default(),
                },
            )
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn built_in_packs_contain_1000_unique_complete_entries() {
        let packs = built_in_packs();
        assert_eq!(packs.len(), 5);
        let expected_counts = [100usize, 200, 200, 300, 200];
        let mut seen = HashSet::new();
        let mut total = 0usize;

        for (pack, &exp_len) in packs.iter().zip(&expected_counts) {
            assert_eq!(
                pack.words.len(),
                exp_len,
                "pack '{}' count mismatch",
                pack.id
            );
            for w in &pack.words {
                let en = w.en.trim();
                let ru = w.ru.trim();
                let zh = w.zh.trim();
                let ex_en = w.example_en.trim();
                let ex_ru = w.example_ru.trim();
                let ex_zh = w.example_zh.trim();
                let tag = w.tag.trim();
                assert!(!en.is_empty(), "empty en in {}", pack.id);
                assert!(!ru.is_empty(), "empty ru for '{en}'");
                assert!(!zh.is_empty(), "empty zh for '{en}'");
                assert!(!ex_en.is_empty(), "empty example_en for '{en}'");
                assert!(!ex_ru.is_empty(), "empty example_ru for '{en}'");
                assert!(!ex_zh.is_empty(), "empty example_zh for '{en}'");
                assert!(!tag.is_empty(), "empty tag for '{en}'");
                assert!(seen.insert(en.to_lowercase()), "duplicate '{en}'");
                total += 1;
            }
        }
        assert_eq!(total, 1000);
    }
}
