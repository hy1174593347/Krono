// 系统通知相关逻辑。（AI 补充的中文注释）
use crate::i18n::Lang;
use crate::storage::index::VaultTaskRow;
use krono_core::daily::SimpleDate;
use std::collections::HashSet;
use std::time::Instant;

pub fn send_task_notification(summary: &str, body: &str) -> Result<(), String> {
    #[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
    {
        notify_rust::Notification::new()
            .appname("Krono")
            .summary(summary)
            .body(body)
            .show()
            .map(|_| ())
            .map_err(|e| format!("notification error: {e}"))
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
    {
        let _ = (summary, body);
        Ok(())
    }
}

#[derive(Default)]
pub struct TaskNotificationTracker {
    notified_day: Option<SimpleDate>,
    notified_keys: HashSet<String>,
    last_check: Option<Instant>,
}

impl TaskNotificationTracker {
    pub fn next_due_batch(
        &mut self,
        tasks: &[VaultTaskRow],
        today: SimpleDate,
        lang: Lang,
    ) -> Option<(String, String)> {
        if let Some(last) = self.last_check {
            if last.elapsed().as_secs() < 60 {
                return None;
            }
        }
        self.last_check = Some(Instant::now());

        if self.notified_day != Some(today) {
            self.notified_day = Some(today);
            self.notified_keys.clear();
        }

        let mut fresh: Vec<&VaultTaskRow> = Vec::new();
        for t in tasks {
            if t.done {
                continue;
            }
            let Some(due) = t.due_date else {
                continue;
            };
            if due > today {
                continue;
            }
            let key = format!("{}:{}:{}", t.path, t.task_idx, due.format_iso());
            if self.notified_keys.insert(key) {
                fresh.push(t);
            }
        }

        if fresh.is_empty() {
            return None;
        }

        let summary = match lang {
            Lang::Ru => format!("Krono: задачи на сегодня ({})", fresh.len()),
            Lang::En => format!("Krono: due tasks ({})", fresh.len()),
            Lang::Zh => format!("Krono：今日待办任务（{}）", fresh.len()),
        };
        let body = if fresh.len() == 1 {
            fresh[0].clean_text.clone()
        } else {
            let preview: Vec<String> = fresh
                .iter()
                .take(3)
                .map(|t| format!("• {}", t.clean_text))
                .collect();
            preview.join("\n")
        };
        Some((summary, body))
    }
}

#[cfg(test)]
#[path = "../tests/unit/krono_desktop__notifications__tests.rs"]
mod tests;
