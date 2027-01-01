//! 文字匹配：查找、过滤和按条件变样式共用一套规则。
//!
//! 把原文逐字折成比较用的字，同时记着每个字在原文里的位置，所以忽略大小写、重音、
//! 汉字之间的空格以后，仍然能准确指出原文的哪一段对上了。

use std::ops::Range;

/// 怎样算对上。默认不区分大小写，其余按字面。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// 区分大小写。
    pub case: bool,
    /// 忽略重音符号：`cafe` 能找到 `café`。
    pub accents: bool,
    /// 忽略汉字、假名、谚文之间的空格：`项目计划` 能找到 `项目 计划`。
    pub spaces: bool,
    /// 只认整个单词：`art` 不会找到 `start`。汉字之间没有分词，不受影响。
    pub word: bool,
    /// 必须和整段文字相同。
    pub exact: bool,
}

/// 折好的一个字：比较用的字，和原文里的字节范围。
#[derive(Clone, Copy, Debug)]
struct Cell {
    c: char,
    start: usize,
    end: usize,
}

#[derive(Clone, Debug)]
pub struct Matcher {
    needle: Vec<char>,
    options: Options,
}

impl Matcher {
    pub fn new(needle: &str, options: Options) -> Self {
        Self {
            needle: fold(needle, options).iter().map(|c| c.c).collect(),
            options,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.needle.is_empty()
    }

    pub fn contains(&self, text: &str) -> bool {
        self.needle.is_empty() || !self.find(text, 1).is_empty()
    }

    /// 全部对上的位置，互不重叠。空的查找词没有位置。
    pub fn ranges(&self, text: &str) -> Vec<Range<usize>> {
        self.find(text, usize::MAX)
    }

    fn find(&self, text: &str, limit: usize) -> Vec<Range<usize>> {
        let mut out = Vec::new();
        let len = self.needle.len();
        if len == 0 || (text.len() < len && !self.options.accents) && text.is_ascii() {
            return out;
        }
        let cells = fold(text, self.options);
        let mut at = 0;
        while at + len <= cells.len() && out.len() < limit {
            let hit = cells[at..at + len]
                .iter()
                .zip(&self.needle)
                .all(|(cell, c)| cell.c == *c);
            if hit && self.fits(&cells, at, at + len) {
                out.push(cells[at].start..cells[at + len - 1].end);
                at += len;
            } else {
                at += 1;
            }
        }
        out
    }

    fn fits(&self, cells: &[Cell], from: usize, to: usize) -> bool {
        // 一个字折成几个时（例如 İ），不能只对上半个。
        let splits = |i: usize| i > 0 && i < cells.len() && cells[i].start == cells[i - 1].start;
        if splits(from) || splits(to) {
            return false;
        }
        if self.options.exact && (from != 0 || to != cells.len()) {
            return false;
        }
        // 两个字紧挨着、又都属于拼音文字的单词时，中间不是词的边界。
        let joined = |i: usize| {
            i > 0
                && i < cells.len()
                && in_word(cells[i - 1].c)
                && in_word(cells[i].c)
                && cells[i - 1].end == cells[i].start
        };
        !self.options.word || !(joined(from) || joined(to))
    }
}

fn in_word(c: char) -> bool {
    (c.is_alphanumeric() || c == '_') && !is_cjk(c)
}

/// 汉字、假名、谚文和全角标点：这些文字之间的空格没有意义。
fn is_cjk(c: char) -> bool {
    matches!(u32::from(c),
        0x2E80..=0x303F | 0x3041..=0x33FF | 0x3400..=0x4DBF | 0x4E00..=0x9FFF
        | 0xAC00..=0xD7AF | 0xF900..=0xFAFF | 0xFF01..=0xFFEF | 0x20000..=0x3FFFF)
        && c != '\u{3000}'
}

fn fold(text: &str, options: Options) -> Vec<Cell> {
    let mut out = Vec::with_capacity(text.len().min(256));
    for (start, c) in text.char_indices() {
        let end = start + c.len_utf8();
        if options.accents && is_mark(c) {
            // 单独写的重音符号并进前一个字，替换时不会剩下半个。
            if let Some(last) = out.last_mut() {
                let last: &mut Cell = last;
                last.end = end;
            }
            continue;
        }
        let mut push = |c: char| {
            let c = if options.accents { plain(c) } else { c };
            // 词尾的 ς 和 σ 是同一个字母。
            let c = if c == 'ς' && !options.case { 'σ' } else { c };
            out.push(Cell { c, start, end });
        };
        if options.case {
            push(c);
        } else {
            for c in c.to_lowercase() {
                if !(options.accents && is_mark(c)) {
                    push(c);
                }
            }
        }
    }
    if options.spaces {
        let mut keep = vec![true; out.len()];
        let mut at = 0;
        while at < out.len() {
            if !out[at].c.is_whitespace() {
                at += 1;
                continue;
            }
            let from = at;
            while at < out.len() && out[at].c.is_whitespace() {
                at += 1;
            }
            if from > 0 && at < out.len() && is_cjk(out[from - 1].c) && is_cjk(out[at].c) {
                keep[from..at].fill(false);
            }
        }
        let mut kept = keep.into_iter();
        out.retain(|_| kept.next().unwrap_or(true));
    }
    out
}

fn is_mark(c: char) -> bool {
    matches!(u32::from(c), 0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF)
}

/// 带重音的拉丁字母和它的基本字母。一行一个基本字母，后面都是它的变体。
const ACCENTS: &[(char, &str)] = &[
    ('a', "àáâãäåāăąǎǟǡǻȁȃȧạảấầẩẫậắằẳẵặ"),
    ('c', "çćĉċč"),
    ('d', "ďđḍ"),
    ('e', "èéêëēĕėęěȅȇȩẹẻẽếềểễệ"),
    ('g', "ĝğġģǧǵ"),
    ('h', "ĥħḥ"),
    ('i', "ìíîïĩīĭįıǐȉȋỉị"),
    ('j', "ĵǰ"),
    ('k', "ķǩ"),
    ('l', "ĺļľŀł"),
    ('n', "ñńņňŉǹ"),
    ('o', "òóôõöøōŏőơǒǫǭǿȍȏȫȭȯȱọỏốồổỗộớờởỡợ"),
    ('r', "ŕŗřȑȓ"),
    ('s', "śŝşšșṣ"),
    ('t', "ţťŧțṭ"),
    ('u', "ùúûüũūŭůűųưǔǖǘǚǜȕȗụủứừửữự"),
    ('w', "ŵẁẃẅ"),
    ('y', "ýÿŷȳỳỵỷỹ"),
    ('z', "źżžẓ"),
];

fn plain(c: char) -> char {
    if c.is_ascii() || u32::from(c) > 0x1EFF {
        return c;
    }
    let small = c.to_lowercase().next().unwrap_or(c);
    ACCENTS
        .iter()
        .find(|(_, all)| all.contains(small))
        .map_or(c, |(base, _)| {
            if small == c {
                *base
            } else {
                base.to_ascii_uppercase()
            }
        })
}

#[cfg(test)]
#[path = "../tests/unit/mm_style__textmatch__tests.rs"]
mod tests;
