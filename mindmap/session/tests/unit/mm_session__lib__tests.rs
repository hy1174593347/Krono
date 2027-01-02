// mm_session 的 lib 模块的单元测试（从 src 迁移而来，由 #[path] 钩子引入编译）。（AI 补充的中文注释）
// Auto-moved from mindmap/session/src/lib.rs (mod tests)

use super::*;
use serde_json::json;

#[test]
fn rename_references_only_touches_known_id_fields() {
    let mut extra = mm_model::Extra::new();
    extra.insert("href".into(), json!("xmind:#a"));
    extra.insert("labels".into(), json!(["a"]));
    extra.insert("notes".into(), json!({"plain": {"content": "a"}}));
    extra.insert(
        "summaries".into(),
        json!([{"id": "s", "topicId": "a", "range": "(0,0)"}]),
    );
    extra.insert(
        "extensions".into(),
        json!([
            {"provider": "org.xmind.ui.task", "content": {"status": "todo",
                "dependencies": [{"type": "FS", "id": "a"}]}},
            {"provider": "org.xmind.ui.other", "content": {"id": "a"}}
        ]),
    );
    extra.insert("custom".into(), json!({"topicId": "a"}));
    let mut renamed = HashMap::new();
    renamed.insert("a".to_string(), "new".to_string());
    rename_references(&mut extra, &renamed);
    assert_eq!(extra["href"], json!("xmind:#new"));
    assert_eq!(extra["summaries"][0]["topicId"], json!("new"));
    assert_eq!(
        extra["extensions"][0]["content"]["dependencies"][0]["id"],
        json!("new")
    );
    assert_eq!(extra["labels"], json!(["a"]));
    assert_eq!(extra["notes"]["plain"]["content"], json!("a"));
    assert_eq!(extra["extensions"][1]["content"]["id"], json!("a"));
    assert_eq!(extra["custom"]["topicId"], json!("a"));
}

fn temp_dir(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "mm-save-tabs-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    std::fs::create_dir_all(&dir).expect("创建临时目录");
    dir
}

fn make_saved_file(path: &Path, seed: u64, child_title: Option<&str>) -> String {
    let mut s = Session::blank_seeded(seed);
    let root_id = s
        .doc()
        .topic(s.doc().sheets()[0].root)
        .expect("root")
        .id
        .clone();
    if let Some(title) = child_title {
        let mut args = Args::new();
        args.insert("parent".into(), json!(root_id));
        args.insert("title".into(), json!(title));
        s.run("topic.addChild", &args).expect("addChild");
    }
    let mut save_args = Args::new();
    save_args.insert("path".into(), json!(path.to_str().expect("utf8")));
    s.run("file.saveAs", &save_args).expect("saveAs");
    root_id
}

fn topic_titles_on_disk(path: &Path) -> Vec<String> {
    let s = Session::open(path).expect("重新打开磁盘文件");
    let root = s.doc().sheets()[0].root;
    s.doc()
        .walk(root)
        .filter_map(|k| s.doc().topic(k))
        .map(|t| t.title_str().to_string())
        .collect()
}

#[test]
fn save_dirty_tabs_conflict_on_second_tab_does_not_lose_cut_topic() {
    let dir = temp_dir("cross-cut");
    let path_a = dir.join("A.xmind");
    let path_b = dir.join("B.xmind");
    make_saved_file(&path_a, 10, Some("唯一副本"));
    let root_b = make_saved_file(&path_b, 20, None);

    let mut session = Session::open(&path_a).expect("打开 A");
    let child_a = {
        let root = session.doc().sheets()[0].root;
        let child_key = session.doc().topic(root).expect("root").children()[0];
        session.doc().topic(child_key).expect("child").id.clone()
    };

    // 1. 从 A 剪切唯一子主题
    let mut cut_args = Args::new();
    cut_args.insert("topic".into(), json!(child_a));
    session.run("edit.cut", &cut_args).expect("cut");

    // 2. 新建标签页打开 B 并粘贴
    session.run("file.newTab", &Args::new()).expect("newTab");
    let mut open_b = Args::new();
    open_b.insert("path".into(), json!(path_b.to_str().expect("utf8")));
    session.run("file.open", &open_b).expect("open B");
    let mut paste_args = Args::new();
    paste_args.insert("topic".into(), json!(root_b));
    session.run("edit.paste", &paste_args).expect("paste");

    // 3. 模拟外部编辑者先修改并保存了 B
    let mut external = Session::open(&path_b).expect("外部打开 B");
    let mut add_ext = Args::new();
    add_ext.insert("parent".into(), json!(root_b));
    add_ext.insert("title".into(), json!("外部更改"));
    external.run("topic.addChild", &add_ext).expect("外部添加");
    external.run("file.save", &Args::new()).expect("外部保存 B");

    // 4. 自动保存脏标签页必须报 Conflict，且 A 仍保留「唯一副本」，B 仍保留「外部更改」
    let err = session
        .save_dirty_tabs()
        .expect_err("B 发生冲突时整次保存必须失败");
    assert!(
        matches!(err, CommandError::Conflict(_)),
        "预期 Conflict，实际：{err:?}"
    );
    let titles_a = topic_titles_on_disk(&path_a);
    let titles_b = topic_titles_on_disk(&path_b);
    assert!(
        titles_a.iter().any(|t| t == "唯一副本"),
        "冲突发生时 A 不能先落盘删掉唯一副本，实际：{titles_a:?}"
    );
    assert!(
        titles_b.iter().any(|t| t == "外部更改"),
        "冲突发生时不能覆盖 B 的外部更改，实际：{titles_b:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_dirty_tabs_rejects_duplicate_target_paths() {
    let dir = temp_dir("dup-path");
    let path_a = dir.join("A.xmind");
    let root_a = make_saved_file(&path_a, 30, Some("原始内容"));

    let mut session = Session::open(&path_a).expect("标签 1 打开 A");
    let mut add1 = Args::new();
    add1.insert("parent".into(), json!(root_a));
    add1.insert("title".into(), json!("标签1改动"));
    session.run("topic.addChild", &add1).expect("标签1修改");

    session.run("file.newTab", &Args::new()).expect("newTab");
    let mut open_a = Args::new();
    open_a.insert("path".into(), json!(path_a.to_str().expect("utf8")));
    session.run("file.open", &open_a).expect("标签 2 打开 A");
    let mut add2 = Args::new();
    add2.insert("parent".into(), json!(root_a));
    add2.insert("title".into(), json!("标签2改动"));
    session.run("topic.addChild", &add2).expect("标签2修改");

    let err = session
        .save_dirty_tabs()
        .expect_err("两个脏标签指向同一目标文件必须拒绝");
    assert!(
        matches!(err, CommandError::BadArgs(_)),
        "预期 BadArgs，实际：{err:?}"
    );
    let titles_a = topic_titles_on_disk(&path_a);
    assert_eq!(titles_a, vec!["中心主题", "原始内容"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_dirty_tabs_conflict_preserves_files_regardless_of_tab_order() {
    let dir = temp_dir("reverse-order");
    let path_a = dir.join("A.xmind");
    let path_b = dir.join("B.xmind");
    make_saved_file(&path_a, 40, Some("唯一副本"));
    let root_b = make_saved_file(&path_b, 50, None);

    // 先打开 B（标签 0），再新建标签打开 A（标签 1）
    let mut session = Session::open(&path_b).expect("打开 B");
    session.run("file.newTab", &Args::new()).expect("newTab");
    let mut open_a = Args::new();
    open_a.insert("path".into(), json!(path_a.to_str().expect("utf8")));
    session.run("file.open", &open_a).expect("open A");
    let child_a = {
        let root = session.doc().sheets()[0].root;
        let child_key = session.doc().topic(root).expect("root").children()[0];
        session.doc().topic(child_key).expect("child").id.clone()
    };

    // 从 A 剪切并切回标签 0（B）粘贴
    let mut cut_args = Args::new();
    cut_args.insert("topic".into(), json!(child_a));
    session.run("edit.cut", &cut_args).expect("cut");
    let mut switch_b = Args::new();
    switch_b.insert("activateIndex".into(), json!(0));
    session.run("file.newTab", &switch_b).expect("切到 B");
    let mut paste_args = Args::new();
    paste_args.insert("topic".into(), json!(root_b));
    session.run("edit.paste", &paste_args).expect("paste");

    // 模拟外部修改 A（处于第 2 个标签位置）
    let mut external = Session::open(&path_a).expect("外部打开 A");
    let root_a = external
        .doc()
        .topic(external.doc().sheets()[0].root)
        .expect("root")
        .id
        .clone();
    let mut add_ext = Args::new();
    add_ext.insert("parent".into(), json!(root_a));
    add_ext.insert("title".into(), json!("外部改A"));
    external.run("topic.addChild", &add_ext).expect("外部添加");
    external.run("file.save", &Args::new()).expect("外部保存 A");

    let err = session
        .save_dirty_tabs()
        .expect_err("第 2 个标签页 A 冲突时必须整批拒绝");
    assert!(matches!(err, CommandError::Conflict(_)));
    assert!(topic_titles_on_disk(&path_a).iter().any(|t| t == "外部改A"));
    assert!(
        topic_titles_on_disk(&path_a)
            .iter()
            .any(|t| t == "唯一副本")
    );
    assert_eq!(topic_titles_on_disk(&path_b), vec!["中心主题"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_dirty_tabs_rolls_back_first_tab_when_second_tab_fails_mid_write() {
    let dir = temp_dir("mid-write-rollback");
    let path_a = dir.join("A.xmind");
    let path_b = dir.join("B.xmind");
    make_saved_file(&path_a, 60, Some("唯一副本"));
    let root_b = make_saved_file(&path_b, 70, None);

    let mut session = Session::open(&path_a).expect("打开 A");
    let child_a = {
        let root = session.doc().sheets()[0].root;
        let child_key = session.doc().topic(root).expect("root").children()[0];
        session.doc().topic(child_key).expect("child").id.clone()
    };
    let mut cut_args = Args::new();
    cut_args.insert("topic".into(), json!(child_a));
    session.run("edit.cut", &cut_args).expect("cut");
    session.run("file.newTab", &Args::new()).expect("newTab");
    let mut open_b = Args::new();
    open_b.insert("path".into(), json!(path_b.to_str().expect("utf8")));
    session.run("file.open", &open_b).expect("open B");
    let mut paste_args = Args::new();
    paste_args.insert("topic".into(), json!(root_b));
    session.run("edit.paste", &paste_args).expect("paste");

    // 阶段 1 预检均通过；在提交第 2 个标签页（B）之前（此时 A 已替换落盘），
    // 模拟外部进程恰好写入了 B，触发第 2 页提交冲突并回滚 A。
    let path_b_for_hook = path_b.clone();
    let root_b_for_hook = root_b.clone();
    let err = session
        .save_dirty_tabs_with_hook(move |pos, _| {
            if pos == 1 {
                let mut external = Session::open(&path_b_for_hook).expect("外部打开 B");
                let mut add_ext = Args::new();
                add_ext.insert("parent".into(), json!(root_b_for_hook));
                add_ext.insert("title".into(), json!("中途外部写入"));
                external.run("topic.addChild", &add_ext).expect("外部添加");
                external.run("file.save", &Args::new()).expect("外部保存 B");
            }
            Ok(())
        })
        .expect_err("第 2 页中途冲突必须失败并回滚第 1 页");

    assert!(
        matches!(err, CommandError::Conflict(_)),
        "预期 Conflict，实际：{err:?}"
    );
    // 第 1 页 A 必须已回滚，磁盘上仍保留「唯一副本」
    assert!(
        topic_titles_on_disk(&path_a)
            .iter()
            .any(|t| t == "唯一副本"),
        "中途失败后 A 必须回滚恢复唯一副本"
    );
    // 第 2 页 B 的外部更改不能被覆盖
    assert!(
        topic_titles_on_disk(&path_b)
            .iter()
            .any(|t| t == "中途外部写入"),
        "中途失败时不能覆盖 B 的外部写入"
    );
    // 两个标签在内存中仍应保持未保存（dirty）状态
    assert!(session.tabs().all(Session::is_dirty));
    let _ = std::fs::remove_dir_all(&dir);
}
