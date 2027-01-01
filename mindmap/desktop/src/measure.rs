//! 用界面的真实字体量字，布局和画面因此用同一套尺寸。

use eframe::egui;
use mm_layout::{Face, Size, TextMeasurer};

pub struct EguiMeasurer<'a> {
    ctx: &'a egui::Context,
    map_fonts: bool,
}

impl<'a> EguiMeasurer<'a> {
    pub fn new(ctx: &'a egui::Context) -> Self {
        Self {
            ctx,
            map_fonts: crate::fonts::installed(ctx),
        }
    }
}

impl TextMeasurer for EguiMeasurer<'_> {
    fn measure(&self, text: &str, font_size: f32) -> Size {
        self.measure_face(text, &Face::plain(font_size))
    }

    fn measure_face(&self, text: &str, face: &Face) -> Size {
        let font = egui::FontId::new(face.size, crate::fonts::family(face, self.map_fonts));
        let galley = self
            .ctx
            .fonts_mut(|fonts| fonts.layout_no_wrap(text.to_string(), font, egui::Color32::BLACK));
        let size = galley.size();
        Size {
            w: size.x,
            // 空标题也要占一行的高度。
            h: size.y.max(face.size * 1.2),
        }
    }
}

use egui::epaint::text::{Fonts, LayoutJob, TextOptions};
use std::{cell::RefCell, collections::HashMap, sync::Arc};

/// 大图量字独立使用与 eframe 相同的字体提供器，立即释放临时网格。
/// 只留按字号和完整文本查找的尺寸，避免把十万份网格带入下一帧。
pub(super) struct Dimensions {
    scale: f32,
    options: TextOptions,
    definitions: egui::FontDefinitions,
    fonts: RefCell<Fonts>,
    map_fonts: bool,
    sizes: RefCell<HashMap<(u32, egui::FontFamily), HashMap<String, Size>>>,
    bytes: std::cell::Cell<usize>,
}
impl Dimensions {
    pub fn new(ctx: &egui::Context) -> Self {
        let scale = ctx.pixels_per_point();
        let (options, definitions) = ctx.fonts(|f| (*f.options(), f.definitions().clone()));
        let map_fonts = crate::fonts::installed(ctx);
        Self::with_fonts(scale, options, definitions, map_fonts)
    }

    fn with_fonts(
        scale: f32,
        options: TextOptions,
        definitions: egui::FontDefinitions,
        map_fonts: bool,
    ) -> Self {
        let mut providers: Vec<Arc<dyn egui::epaint::text::FontProvider>> = vec![Arc::new(
            egui_system_font_provider::SystemFontProvider::new(),
        )];
        if map_fonts {
            providers.push(Arc::new(crate::fonts::MapFonts));
        }
        let fonts = Fonts::new(options, definitions.clone()).with_font_providers(providers);
        Self {
            scale,
            options,
            definitions,
            fonts: RefCell::new(fonts),
            map_fonts,
            sizes: Default::default(),
            bytes: Default::default(),
        }
    }
    pub fn matches(&self, ctx: &egui::Context) -> bool {
        self.scale == ctx.pixels_per_point()
            && self.map_fonts == crate::fonts::installed(ctx)
            && ctx.fonts(|f| f.options() == &self.options && f.definitions() == &self.definitions)
    }
}
impl TextMeasurer for Dimensions {
    fn prepare_titles<'a>(&self, titles: &mut dyn Iterator<Item = (&'a str, Face<'a>)>) {
        // 缓存非空表示已经排过一次。后续增量编辑继续沿用缓存。
        if self.bytes.get() != 0 {
            return;
        }
        let lanes = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
        if lanes < 2 {
            return;
        }
        let mut jobs = Vec::new();
        let mut budget = 16 * 1024 * 1024;
        for (text, face) in titles {
            let cost = text.len() + 64;
            if cost > budget {
                break;
            }
            budget -= cost;
            jobs.push((text, face));
        }
        if jobs.len() < 16_384 {
            return;
        }
        let scale = self.scale;
        let options = self.options;
        let map_fonts = self.map_fonts;
        // 各核快慢不一（性能核、能效核），按小块领活，不平均分。
        let next = std::sync::atomic::AtomicUsize::new(0);
        let chunks: Vec<_> = jobs.chunks(512).collect();
        let work = |measurer: &Self| {
            while let Some(chunk) =
                chunks.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
            {
                for (text, face) in *chunk {
                    measurer.measure_face(text, face);
                }
            }
        };
        std::thread::scope(|scope| {
            let mut workers = Vec::new();
            for _ in 1..lanes {
                let definitions = self.definitions.clone();
                let work = &work;
                // 线程没建起来时，活由其余线程领走。中途退出的那一块稍后按原路径逐个量。
                if let Ok(worker) = std::thread::Builder::new().spawn_scoped(scope, move || {
                    let local = Self::with_fonts(scale, options, definitions, map_fonts);
                    work(&local);
                    local.sizes.into_inner()
                }) {
                    workers.push(worker);
                }
            }
            work(self);
            let mut sizes = self.sizes.borrow_mut();
            for worker in workers {
                if let Ok(batch) = worker.join() {
                    for (key, entries) in batch {
                        let dest = sizes.entry(key).or_default();
                        dest.reserve(entries.len());
                        for (text, size) in entries {
                            let cost = text.len() + 64;
                            if dest.insert(text, size).is_none() {
                                self.bytes.set(self.bytes.get() + cost);
                            }
                        }
                    }
                }
            }
        });
    }

    fn measure(&self, text: &str, font_size: f32) -> Size {
        self.measure_face(text, &Face::plain(font_size))
    }

    fn measure_face(&self, text: &str, face: &Face) -> Size {
        let key = (
            face.size.to_bits(),
            crate::fonts::family(face, self.map_fonts),
        );
        let mut sizes = self.sizes.borrow_mut();
        if let Some(size) = sizes.get(&key).and_then(|m| m.get(text)) {
            return *size;
        }
        let job = LayoutJob::simple(
            text.to_owned(),
            egui::FontId::new(face.size, key.1.clone()),
            egui::Color32::BLACK,
            f32::INFINITY,
        );
        let mut fonts = self.fonts.borrow_mut();
        if fonts.font_atlas_fill_ratio() > 0.8 {
            fonts.begin_pass(self.options, Default::default());
        }
        let size = fonts.layout_uncached(self.scale, Arc::new(job)).size();
        let measured = Size {
            w: size.x,
            h: size.y.max(face.size * 1.2),
        };
        let cost = text.len() + 64;
        if self.bytes.get() + cost <= 16 * 1024 * 1024 {
            sizes
                .entry(key)
                .or_default()
                .insert(text.to_owned(), measured);
            self.bytes.set(self.bytes.get() + cost);
        }
        measured
    }
}

#[cfg(test)]
#[path = "../tests/unit/mm_desktop__measure__tests.rs"]
mod tests;
