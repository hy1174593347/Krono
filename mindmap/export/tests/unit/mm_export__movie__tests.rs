// Auto-moved from mindmap/export/src/movie.rs (mod tests)

use super::*;
use mm_model::{Sheet, Topic};

/// 电脑上没有 ffmpeg，或者它坏了，都还能录出视频，并且如实说用的是哪种编码。
#[test]
fn a_missing_or_broken_ffmpeg_still_gives_a_playable_mp4() {
    let mut doc = Document::default();
    let root = doc.create(Topic::new("r", Some("根".into()))).unwrap();
    doc.push_sheet(Sheet {
        id: "s".into(),
        title: None,
        root,
        extra: Default::default(),
    })
    .unwrap();
    let layout = mm_layout::layout_sheet(
        &doc,
        0,
        &mm_layout::EstimateMeasurer,
        &mm_layout::Metrics::default(),
    )
    .unwrap();
    let growth = Growth::new(layout, 2.0);
    let overlays = Overlays::default();
    let input = MovieInput {
        doc: &doc,
        sheet: 0,
        growth: &growth,
        images: HashMap::new(),
        overlays: &overlays,
        size: (160, 90),
        fps: 2,
    };
    for ffmpeg in [None, Some(Path::new("/没有/这个/ffmpeg"))] {
        let movie = growth_movie(&input, MovieFormat::Mp4, ffmpeg, &|_, _| true).unwrap();
        assert_eq!(movie.codec, "mjpeg");
        assert_eq!(&movie.bytes[4..8], b"ftyp");
        assert!(movie.frames >= 4);
    }
}
