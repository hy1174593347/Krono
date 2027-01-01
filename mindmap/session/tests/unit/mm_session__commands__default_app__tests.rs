// Auto-moved from mindmap/session/src/commands/default_app.rs (mod tests)

#[test]
fn linux_entries_point_to_this_program() {
    let home = std::env::temp_dir().join(format!("ramo-default-{}", std::process::id()));
    super::write_linux_entries(&home, std::path::Path::new("/opt/我的 程序/100%/ramo")).unwrap();
    let entry = std::fs::read_to_string(home.join("applications/ramo.desktop")).unwrap();
    assert!(entry.contains("Exec=\"/opt/我的 程序/100%%/ramo\" %f"));
    assert!(home.join("mime/packages/ramo.xml").exists());
    std::fs::remove_dir_all(&home).unwrap();
}
