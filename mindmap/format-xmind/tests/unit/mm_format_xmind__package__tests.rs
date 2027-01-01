// Auto-moved from mindmap/format-xmind/src/package.rs (mod tests)

use super::*;

/// 每个条目都不大、加起来超限的包也要拒绝，不能一直解到内存用完。
#[test]
fn salvage_stops_when_the_whole_package_is_too_big() {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for i in 0..5 {
        zip.start_file(format!("{i}.xml"), zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut zip, &[0; 1000]).unwrap();
    }
    let bytes = zip.finish().unwrap().into_inner();
    assert_eq!(salvage_within(&bytes, 5000).unwrap().entries.len(), 5);
    assert!(salvage_within(&bytes, 4999).is_err());
    // 没有目录、只能逐个找时，上限同样有效。
    let cut = &bytes[..bytes.len() - 30];
    assert_eq!(salvage_within(cut, 5000).unwrap().entries.len(), 5);
    assert!(salvage_within(cut, 4999).is_err());
}

#[test]
fn a_package_cut_anywhere_gives_back_what_was_written_before_the_cut() {
    let data = |step: usize| (0..3000).map(|i| (i * step % 251) as u8).collect();
    let whole = BTreeMap::from([("a.json".to_string(), data(7)), ("b.bin".into(), data(11))]);
    let bytes = pack_entries(&whole).unwrap();
    let mut best = 0;
    for cut in 0..bytes.len() {
        let Ok(found) = salvage_zip_entries(&bytes[..cut]) else {
            continue;
        };
        for (name, data) in &found.entries {
            assert_eq!(data, &whole[name], "说是完整的就必须完整：{cut}");
        }
        for (name, data) in &found.partial {
            assert!(whole[name].starts_with(data), "找回的部分不能走样：{cut}");
        }
        best = best.max(found.entries.len());
    }
    assert_eq!(best, 2, "只缺目录时两个条目都能找回");
}
