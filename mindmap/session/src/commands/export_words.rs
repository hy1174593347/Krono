//! 导出文件里由软件写上去的词（表头、图例标题等），跟着界面语言走。

use crate::Session;

/// 第一行是语言代码，第一列是简体中文，也是查找用的键。
const TABLE: &str = include_str!("../../locales/export.tsv");

impl Session {
    /// `zh` 在当前界面语言里的写法；表里没有就原样返回。
    pub(crate) fn export_word(&self, zh: &'static str) -> &'static str {
        let mut lines = TABLE.lines();
        let code = self.language_code();
        let column = lines
            .next()
            .and_then(|head| head.split('\t').position(|c| c == code))
            .unwrap_or(0);
        lines
            .find(|line| line.split('\t').next() == Some(zh))
            .and_then(|line| line.split('\t').nth(column))
            .unwrap_or(zh)
    }

    pub(crate) fn gantt_words(&self) -> mm_export::GanttWords {
        mm_export::GanttWords {
            heading: self.export_word("甘特图"),
            task: self.export_word("任务"),
            date: self.export_word("日期"),
            progress: self.export_word("进度"),
            empty: self.export_word("这张画布还没有任务"),
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/mm_session__commands__export_words__tests.rs"]
mod tests;
