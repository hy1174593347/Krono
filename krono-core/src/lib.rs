//! krono-core 库入口：核心数据模型与纯逻辑（无 UI 依赖）。（AI 补充的中文注释）
#![cfg_attr(not(test), deny(clippy::unwrap_used, clippy::expect_used))]

/// 模块：批量 edit。
pub mod bulk_edit;
/// 模块：画布。
pub mod canvas;
/// 模块：capture。
pub mod capture;
/// 模块：集合。
pub mod collection;
/// 模块：crypto。
pub mod crypto;
/// 模块：每日。
pub mod daily;
/// 模块：差异。
pub mod diff;
/// 模块：english。
pub mod english;
/// 模块：导出。
pub mod export;
/// 模块：哈希。
pub mod hash;
/// 模块：索引结构。
pub mod index_schema;
/// 模块：markdown。
pub mod markdown;
/// 模块：mcp policy。
pub mod mcp_policy;
/// 模块：笔记。
pub mod note;
/// 模块：路径。
pub mod path;
/// 模块：搜索。
pub mod search;
/// 模块：smart 文本。
pub mod smart_text;
/// 模块：分镜。
pub mod storyboard;
/// 模块：同步 plan。
pub mod sync_plan;
/// 模块：tasks。
pub mod tasks;
/// 模块：templates。
pub mod templates;
/// 模块：每周复习。
pub mod weekly_review;
