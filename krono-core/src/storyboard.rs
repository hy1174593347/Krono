//! 分镜数据模型：场景、镜头与剧本解析。（AI 补充的中文注释）
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::fmt::Write;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
/// 枚举：Production Stage。
pub enum ProductionStage {
    #[default]
    Idea,
    Script,
    Filming,
    Editing,
    Published,
}
impl ProductionStage {
    /// 常量：全部。
    pub const ALL: [Self; 5] = [
        Self::Idea,
        Self::Script,
        Self::Filming,
        Self::Editing,
        Self::Published,
    ];
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
/// 枚举：场景状态。
pub enum SceneStatus {
    #[default]
    Draft,
    Ready,
    Filmed,
    Edited,
}
impl SceneStatus {
    /// 常量：全部。
    pub const ALL: [Self; 4] = [Self::Draft, Self::Ready, Self::Filmed, Self::Edited];
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
/// 枚举：分镜模板。
pub enum StoryboardTemplate {
    Blank,
    YouTubeEssay,
    ShortsReels,
    PodcastInterview,
    FilmCommercial,
}
impl StoryboardTemplate {
    /// 常量：全部。
    pub const ALL: [Self; 5] = [
        Self::Blank,
        Self::YouTubeEssay,
        Self::ShortsReels,
        Self::PodcastInterview,
        Self::FilmCommercial,
    ];
}
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
/// 结构体：分镜 Brief。
pub struct StoryboardBrief {
    pub logline: String,
    pub thumbnail_idea: String,
    pub target_sec: u32,
    pub stage: ProductionStage,
    pub template: String,
}
fn default_schema_version() -> u32 {
    1
}

/// 常量：默认 WPM。
pub const DEFAULT_WPM: u32 = 130;
/// 常量：最小 WPM。
pub const MIN_WPM: u32 = 60;
/// 常量：最大 WPM。
pub const MAX_WPM: u32 = 240;

/// 限幅 wpm。
pub fn clamp_wpm(wpm: u32) -> u32 {
    if wpm == 0 {
        DEFAULT_WPM
    } else {
        wpm.clamp(MIN_WPM, MAX_WPM)
    }
}

fn default_wpm() -> u32 {
    DEFAULT_WPM
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
/// 枚举：镜头类别。
pub enum ShotKind {
    #[default]
    ARoll,
    BRoll,
    Sfx,
    OnScreen,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
/// 结构体：镜头。
pub struct Shot {
    #[serde(default)]
    pub camera: String,
    #[serde(default)]
    pub audio: String,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub kind: ShotKind,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub image_path: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
/// 结构体：场景。
pub struct Scene {
    #[serde(default)]
    pub act: String,
    #[serde(default)]
    pub status: SceneStatus,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub duration_sec: u32,
    #[serde(default = "default_true")]
    pub auto_duration: bool,
    #[serde(default)]
    pub shots: Vec<Shot>,
    #[serde(default)]
    pub speech: String,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            act: String::new(),
            status: SceneStatus::Draft,
            id: String::new(),
            title: String::new(),
            duration_sec: 0,
            auto_duration: true,
            shots: Vec::new(),
            speech: String::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
/// 结构体：分镜 Doc。
pub struct StoryboardDoc {
    #[serde(default)]
    pub brief: StoryboardBrief,
    #[serde(default)]
    pub linked_md_path: Option<String>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub md_preamble: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked_md_sha: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked_sb_content_sha: Option<String>,
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub title: String,
    #[serde(default = "default_wpm")]
    pub wpm: u32,
    #[serde(default)]
    pub scenes: Vec<Scene>,
}

impl Default for StoryboardDoc {
    fn default() -> Self {
        Self {
            title: String::new(),
            wpm: DEFAULT_WPM,
            scenes: Vec::new(),
            brief: StoryboardBrief::default(),
            linked_md_path: None,
            md_preamble: String::new(),
            linked_md_sha: None,
            linked_sb_content_sha: None,
            schema_version: default_schema_version(),
        }
    }
}

/// Canonical content excludes both revision stamps to avoid self-reference.
pub fn storyboard_content_json(doc: &StoryboardDoc) -> Result<String, String> {
    let mut content = doc.clone();
    content.linked_md_sha = None;
    content.linked_sb_content_sha = None;
    content.serialize_pretty()
}

impl StoryboardDoc {
    /// 新建。
    pub fn new(title: &str, is_ru: bool) -> Self {
        let scene_title = if is_ru { "Сцена 1" } else { "Scene 1" };
        Self {
            title: title.trim().to_string(),
            wpm: DEFAULT_WPM,
            scenes: vec![Scene {
                id: "sc_1".to_string(),
                title: scene_title.to_string(),
                duration_sec: 0,
                auto_duration: true,
                shots: vec![Shot {
                    id: "sh_1".to_string(),
                    kind: ShotKind::ARoll,
                    note: String::new(),
                    image_path: None,
                    ..Shot::default()
                }],
                speech: String::new(),
                ..Scene::default()
            }],
            ..Self::default()
        }
    }

    /// 转换自模板。
    pub fn from_template(title: &str, template: StoryboardTemplate, is_ru: bool) -> Self {
        use ShotKind::*;
        use StoryboardTemplate::*;
        let local = |ru, en| if is_ru { ru } else { en };
        type Starter = (&'static str, ShotKind, &'static str, &'static str);
        let (name, target, rows): (&str, u32, &[Starter]) = match template {
            Blank => return Self::new(title, is_ru),
            YouTubeEssay => (
                "youtube_essay",
                480,
                &[
                    (local("Хук", "Hook"), ARoll, "CU", local("Голос", "VO")),
                    (
                        local("Контекст и проблема", "Context & Problem"),
                        BRoll,
                        local("Общий план", "Wide"),
                        local("Атмосфера", "Ambience"),
                    ),
                    (
                        local("Разбор решения", "Deep Dive"),
                        OnScreen,
                        local("Запись экрана", "Screen capture"),
                        "VO",
                    ),
                    (
                        local("Вывод и CTA", "Takeaway & CTA"),
                        ARoll,
                        "MS",
                        local("Музыка", "Music"),
                    ),
                ],
            ),
            ShortsReels => (
                "shorts_reels",
                45,
                &[
                    (local("0–3 сек Хук", "0–3s Hook"), ARoll, "CU 9:16", "SFX"),
                    (local("Суть", "Core Punch"), BRoll, "9:16", "VO"),
                    (
                        local("Финал / Петля", "Loop / CTA"),
                        OnScreen,
                        "CU 9:16",
                        local("Петля", "Loop"),
                    ),
                ],
            ),
            PodcastInterview => (
                "podcast_interview",
                1800,
                &[
                    (
                        local("Тизер", "Cold Open"),
                        ARoll,
                        "CU",
                        local("Гость", "Guest"),
                    ),
                    (
                        local("Представление гостя", "Guest Intro"),
                        ARoll,
                        "MS",
                        local("Ведущий", "Host"),
                    ),
                    (
                        local("Блок вопросов", "Core Topics"),
                        ARoll,
                        local("Два плана", "Two-shot"),
                        local("Два микрофона", "Dual mic"),
                    ),
                    (
                        local("Блиц и аутро", "Rapid Fire & Outro"),
                        ARoll,
                        "CU",
                        local("Музыка", "Music"),
                    ),
                ],
            ),
            FilmCommercial => (
                "film_commercial",
                60,
                &[
                    (
                        local("Завязка / Кадр 1", "Opening Frame"),
                        BRoll,
                        local("Общий план", "Wide"),
                        local("Атмосфера", "Ambience"),
                    ),
                    (
                        local("Конфликт / Ритм", "Conflict & Rhythm"),
                        Sfx,
                        "CU",
                        "SFX",
                    ),
                    (
                        local("Кульминация / Продукт", "Climax / Reveal"),
                        BRoll,
                        local("Макро", "Macro"),
                        local("Акцент", "Hit"),
                    ),
                    (
                        local("Пэкшот / Слоган", "Packshot / Tagline"),
                        OnScreen,
                        local("Статика", "Static"),
                        "VO",
                    ),
                ],
            ),
        };
        Self {
            title: title.trim().into(),
            wpm: if template == ShortsReels {
                155
            } else {
                DEFAULT_WPM
            },
            brief: StoryboardBrief {
                template: name.into(),
                target_sec: target,
                stage: if template == PodcastInterview {
                    ProductionStage::Idea
                } else {
                    ProductionStage::Script
                },
                ..Default::default()
            },
            scenes: rows
                .iter()
                .enumerate()
                .map(|(i, &(title, kind, camera, audio))| Scene {
                    id: format!("sc_{}", i + 1),
                    title: title.into(),
                    shots: vec![Shot {
                        id: format!("sh_{}", i + 1),
                        kind,
                        camera: camera.into(),
                        audio: audio.into(),
                        ..Default::default()
                    }],
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }

    /// 解析。
    pub fn parse(raw: &str, fallback_title: &str) -> Result<Self, String> {
        let mut doc: Self =
            serde_json::from_str(raw).map_err(|e| format!("invalid storyboard json: {e}"))?;
        if doc.title.trim().is_empty() {
            doc.title = fallback_title.trim().to_string();
        }
        doc.wpm = clamp_wpm(doc.wpm);
        let mut used_scene_ids: std::collections::HashSet<String> = doc
            .scenes
            .iter()
            .map(|s| s.id.trim())
            .filter(|id| !id.is_empty())
            .map(str::to_string)
            .collect();
        let mut used_shot_ids: std::collections::HashSet<String> = doc
            .scenes
            .iter()
            .flat_map(|s| s.shots.iter().map(|sh| sh.id.trim()))
            .filter(|id| !id.is_empty())
            .map(str::to_string)
            .collect();

        let mut scene_counter = doc.scenes.len();
        let mut shot_counter = 0usize;
        for scene in &mut doc.scenes {
            if scene.id.trim().is_empty() {
                loop {
                    scene_counter += 1;
                    let cand = format!("sc_{scene_counter}");
                    if used_scene_ids.insert(cand.clone()) {
                        scene.id = cand;
                        break;
                    }
                }
            }
            for shot in &mut scene.shots {
                if shot.id.trim().is_empty() {
                    loop {
                        shot_counter += 1;
                        let cand = format!("sh_{shot_counter}");
                        if used_shot_ids.insert(cand.clone()) {
                            shot.id = cand;
                            break;
                        }
                    }
                }
            }
        }
        Ok(doc)
    }

    /// 序列化 pretty。
    pub fn serialize_pretty(&self) -> Result<String, String> {
        let mut s =
            serde_json::to_string_pretty(self).map_err(|e| format!("serialize storyboard: {e}"))?;
        if s.contains('\r') {
            s = s.replace("\r\n", "\n");
        }
        if !s.ends_with('\n') {
            s.push('\n');
        }
        Ok(s)
    }

    /// 搜索文本。
    pub fn search_text(&self) -> String {
        let mut parts = Vec::with_capacity(1 + self.scenes.len() * 3);
        if !self.title.trim().is_empty() {
            parts.push(self.title.trim().to_string());
        }
        parts.extend(
            [
                &self.brief.logline,
                &self.brief.thumbnail_idea,
                &self.md_preamble,
            ]
            .into_iter()
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
        );
        for sc in &self.scenes {
            if !sc.act.trim().is_empty() {
                parts.push(sc.act.trim().into());
            }
            if !sc.title.trim().is_empty() {
                parts.push(sc.title.trim().to_string());
            }
            for sh in &sc.shots {
                for text in [&sh.camera, &sh.audio] {
                    if !text.trim().is_empty() {
                        parts.push(text.trim().into());
                    }
                }
                if !sh.note.trim().is_empty() {
                    parts.push(sh.note.trim().to_string());
                }
            }
            if !sc.speech.trim().is_empty() {
                parts.push(sc.speech.trim().to_string());
            }
        }
        parts.join("\n")
    }

    /// 下一个场景 id。
    pub fn next_scene_id(&self) -> String {
        let existing: Vec<&str> = self.scenes.iter().map(|s| s.id.as_str()).collect();
        next_id("sc", &existing)
    }

    /// 下一个镜头 id。
    pub fn next_shot_id(&self) -> String {
        let existing: Vec<&str> = self
            .scenes
            .iter()
            .flat_map(|s| s.shots.iter().map(|sh| sh.id.as_str()))
            .collect();
        next_id("sh", &existing)
    }
}

/// 下一个 id。
pub fn next_id(prefix: &str, existing: &[&str]) -> String {
    let mut n = existing.len() + 1;
    loop {
        let cand = format!("{prefix}_{n}");
        if !existing.contains(&cand.as_str()) {
            return cand;
        }
        n += 1;
    }
}

/// Estimates spoken duration in seconds from word count; falls back to `DEFAULT_WPM` when `wpm == 0`.
pub fn estimate_duration_sec(speech: &str, wpm: u32) -> u32 {
    let words = speech.split_whitespace().count() as u64;
    if words == 0 {
        return 0;
    }
    let rate = u64::from(clamp_wpm(wpm));
    (words * 60).div_ceil(rate).max(1) as u32
}

/// effective 场景时长。
pub fn effective_scene_duration(scene: &Scene, wpm: u32) -> u32 {
    if scene.auto_duration {
        estimate_duration_sec(&scene.speech, wpm)
    } else {
        scene.duration_sec
    }
}

/// 计算 timecodes。
pub fn compute_timecodes(doc: &StoryboardDoc) -> Vec<(u32, u32)> {
    let mut out = Vec::with_capacity(doc.scenes.len());
    let mut cursor = 0u32;
    for sc in &doc.scenes {
        let dur = effective_scene_duration(sc, doc.wpm);
        let end = cursor.saturating_add(dur);
        out.push((cursor, end));
        cursor = end;
    }
    out
}

/// 总计时长 sec。
pub fn total_duration_sec(doc: &StoryboardDoc) -> u32 {
    doc.scenes
        .iter()
        .map(|sc| effective_scene_duration(sc, doc.wpm))
        .fold(0u32, u32::saturating_add)
}

/// 格式化时长 mmss。
pub fn format_duration_mmss(sec: u32) -> String {
    format!("{:02}:{:02}", sec / 60, sec % 60)
}

/// 格式化 timecode compact。
pub fn format_timecode_compact(sec: u32) -> String {
    format!("{}:{:02}", sec / 60, sec % 60)
}

/// dominant 镜头类别。
pub fn dominant_shot_kind(scene: &Scene) -> ShotKind {
    if scene.shots.is_empty() {
        return ShotKind::ARoll;
    }
    let mut counts: BTreeMap<u8, (usize, usize, ShotKind)> = BTreeMap::new();
    for (idx, sh) in scene.shots.iter().enumerate() {
        let key = match sh.kind {
            ShotKind::ARoll => 0,
            ShotKind::BRoll => 1,
            ShotKind::Sfx => 2,
            ShotKind::OnScreen => 3,
        };
        counts
            .entry(key)
            .and_modify(|(c, _, _)| *c += 1)
            .or_insert((1, idx, sh.kind));
    }
    counts
        .into_values()
        .max_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.cmp(&a.1)))
        .map(|(_, _, k)| k)
        .unwrap_or(ShotKind::ARoll)
}

fn shot_kind_tag(kind: ShotKind) -> &'static str {
    match kind {
        ShotKind::ARoll => "A-roll",
        ShotKind::BRoll => "B-roll",
        ShotKind::Sfx => "SFX",
        ShotKind::OnScreen => "On-screen",
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// 结构体：镜头列出 Item。
pub struct ShotListItem {
    pub scene_idx: usize,
    pub shot_idx: usize,
    pub scene_id: String,
    pub shot_id: String,
    pub scene_title: String,
    pub timecode: (u32, u32),
    pub shot: Shot,
}
/// 收集镜头列出。
pub fn collect_shot_list(
    doc: &StoryboardDoc,
    kind_filter: Option<ShotKind>,
    pending_only: bool,
) -> Vec<ShotListItem> {
    let mut out = Vec::new();
    for (scene_idx, (sc, timecode)) in doc.scenes.iter().zip(compute_timecodes(doc)).enumerate() {
        for (shot_idx, shot) in sc.shots.iter().enumerate() {
            if kind_filter.is_none_or(|k| shot.kind == k) && !(pending_only && shot.done) {
                out.push(ShotListItem {
                    scene_idx,
                    shot_idx,
                    scene_id: sc.id.clone(),
                    shot_id: shot.id.clone(),
                    scene_title: sc.title.clone(),
                    timecode,
                    shot: shot.clone(),
                });
            }
        }
    }
    out
}
/// 镜头 completion counts。
pub fn shot_completion_counts(doc: &StoryboardDoc) -> (usize, usize) {
    doc.scenes
        .iter()
        .flat_map(|s| &s.shots)
        .fold((0, 0), |(done, total), s| {
            (done + usize::from(s.done), total + 1)
        })
}
/// 提取场景 wikilinks。
pub fn extract_scene_wikilinks(scene: &Scene) -> Vec<String> {
    let mut seen = HashSet::new();
    std::iter::once(&scene.speech)
        .chain(scene.shots.iter().map(|s| &s.note))
        .flat_map(|s| s.split("[[").skip(1))
        .filter_map(|s| s.split_once("]]"))
        .map(|(s, _)| s.split_once('|').map_or(s, |(name, _)| name).trim())
        .filter(|s| !s.is_empty() && seen.insert(*s))
        .map(str::to_owned)
        .collect()
}

fn inline(s: &str) -> String {
    s.replace("\r\n", " ").replace(['\r', '\n'], " ")
}
fn encode(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('>', "&gt;")
        .replace('<', "&lt;")
        .replace('|', "&#124;")
        .replace('·', "&#183;")
        .replace('\n', "&#10;")
        .replace('\r', "&#13;")
}
fn decode(s: &str) -> String {
    s.replace("&#13;", "\r")
        .replace("&#10;", "\n")
        .replace("&#183;", "·")
        .replace("&#124;", "|")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}
fn enum_key(value: impl std::fmt::Debug) -> String {
    format!("{value:?}").to_ascii_lowercase()
}
/// 转换到 editable markdown。
pub fn to_editable_markdown(doc: &StoryboardDoc) -> String {
    let mut out = format!(
        "# {}\n\n<!-- krono-script: v1 | wpm:{} | target:{} | stage:{} -->\n",
        inline(&doc.title),
        clamp_wpm(doc.wpm),
        doc.brief.target_sec,
        enum_key(doc.brief.stage)
    );
    for (label, v) in [
        ("Logline", &doc.brief.logline),
        ("Thumbnail", &doc.brief.thumbnail_idea),
    ] {
        if !v.trim().is_empty() {
            let _ = writeln!(out, "> **{label}:** {}", inline(v));
        }
    }
    let preamble_lines: Vec<&str> = doc.md_preamble.lines().collect();
    let preamble = prose(&preamble_lines);
    if !preamble.is_empty() {
        let _ = writeln!(out, "\n{preamble}");
    }
    for (sc, (start, end)) in doc.scenes.iter().zip(compute_timecodes(doc)) {
        let dur = if sc.auto_duration {
            "auto".into()
        } else {
            format!("manual:{}", sc.duration_sec)
        };
        let _ = writeln!(
            out,
            "\n## {} – {} · {} <!-- sc:{} | act:{} | status:{} | dur:{dur} -->\n",
            format_timecode_compact(start),
            format_timecode_compact(end),
            inline(&sc.title),
            encode(&sc.id),
            encode(&sc.act),
            enum_key(sc.status)
        );
        for sh in &sc.shots {
            let check = if sh.done { 'x' } else { ' ' };
            let _ = write!(out, "- [{check}] **[{}]**", shot_kind_tag(sh.kind));
            if !sh.note.is_empty() {
                let _ = write!(out, " {}", inline(&sh.note));
            }
            if !sh.camera.is_empty() || !sh.audio.is_empty() {
                let _ = write!(
                    out,
                    " *(cam: {} · audio: {})*",
                    encode(&sh.camera),
                    encode(&sh.audio)
                );
            }
            let _ = writeln!(out, " <!-- sh:{} -->", encode(&sh.id));
        }
        if !sc.speech.is_empty() {
            if !sc.shots.is_empty() {
                out.push('\n');
            }
            let _ = writeln!(out, "{}", sc.speech);
        }
    }
    out
}

fn comment<'a>(s: &'a str, key: &str) -> (&'a str, &'a str) {
    if let Some((text, meta)) = s
        .trim_end()
        .strip_suffix("-->")
        .and_then(|s| s.rsplit_once("<!--"))
        .filter(|(_, meta)| meta.trim().starts_with(key))
    {
        return (text.trim_end(), meta.trim());
    }
    (s, "")
}
fn value<'a>(meta: &'a str, key: &str) -> Option<&'a str> {
    meta.split('|')
        .filter_map(|s| s.split_once(':'))
        .find_map(|(k, v)| (k.trim() == key).then(|| v.trim()))
}
fn scene_title(s: &str) -> &str {
    let clock = |s: &str| {
        s.trim().split_once(':').is_some_and(|(m, s)| {
            !m.is_empty() && s.len() == 2 && m.bytes().chain(s.bytes()).all(|b| b.is_ascii_digit())
        })
    };
    if let Some((_, title)) = s.split_once('·').filter(|(prefix, _)| {
        prefix
            .split_once(['–', '—', '-'])
            .is_some_and(|(a, b)| clock(a) && clock(b))
    }) {
        title.trim()
    } else {
        s.trim()
    }
}

struct Bullet<'a> {
    id: Option<String>,
    kind: ShotKind,
    done: Option<bool>,
    note: &'a str,
    camera: Option<String>,
    audio: Option<String>,
}
fn shot_prefix(line: &str) -> Option<(Option<bool>, &str)> {
    let line = line
        .trim()
        .strip_prefix(['-', '*'])?
        .strip_prefix(' ')?
        .trim_start();
    let (done, line) = if let Some(rest) = line.strip_prefix("[ ]") {
        (Some(false), rest)
    } else if let Some(rest) = line
        .strip_prefix("[x]")
        .or_else(|| line.strip_prefix("[X]"))
    {
        (Some(true), rest)
    } else {
        (None, line)
    };
    Some((done, line.trim_start().strip_prefix("**[")?))
}
fn bullet(done: Option<bool>, line: &str) -> Option<Bullet<'_>> {
    let (tag, text) = line.split_once("]**")?;
    let kind = match tag.trim().to_lowercase().replace('-', "").as_str() {
        "aroll" => ShotKind::ARoll,
        "broll" => ShotKind::BRoll,
        "sfx" => ShotKind::Sfx,
        "onscreen" | "экран" => ShotKind::OnScreen,
        _ => return None,
    };
    let (text, meta) = comment(text, "sh:");
    if text.contains("<!-- sh:") {
        return None;
    }
    let mut b = Bullet {
        id: value(meta, "sh").map(decode),
        kind,
        done,
        note: text.trim(),
        camera: None,
        audio: None,
    };
    if let Some((note, hints)) = b.note.strip_suffix(")*").and_then(|s| s.rsplit_once("*(")) {
        for part in hints.split('·') {
            if let Some(cam) = part.trim().strip_prefix("cam:") {
                b.camera = Some(decode(cam.trim()));
            } else if let Some(audio) = part.trim().strip_prefix("audio:") {
                b.audio = Some(decode(audio.trim()));
            }
        }
        if b.camera.is_some() || b.audio.is_some() {
            b.note = note.trim_end();
        }
    }
    Some(b)
}
#[derive(Default)]
struct Section<'a> {
    heading: &'a str,
    meta: &'a str,
    shots: Vec<Bullet<'a>>,
    lines: Vec<&'a str>,
}
fn prose(lines: &[&str]) -> String {
    let start = lines
        .iter()
        .position(|s| !s.trim().is_empty())
        .unwrap_or(lines.len());
    let end = lines
        .iter()
        .rposition(|s| !s.trim().is_empty())
        .map_or(start, |i| i + 1);
    lines[start..end].join("\n")
}
fn update_inline(field: &mut String, text: &str) {
    if inline(field).trim() != text.trim() {
        *field = text.trim().into();
    }
}
fn fresh(prefix: &str, used: &mut HashSet<String>) -> String {
    let mut n = used.len() + 1;
    loop {
        let id = format!("{prefix}_{n}");
        if used.insert(id.clone()) {
            return id;
        }
        n += 1;
    }
}

/// 应用 editable markdown。
pub fn apply_editable_markdown(doc: &mut StoryboardDoc, md: &str) -> Result<bool, String> {
    let md = md.replace("\r\n", "\n");
    if md.trim().is_empty() || md == to_editable_markdown(doc) {
        return Ok(false);
    }
    let mut next = doc.clone();
    let mut sections = Vec::<Section>::new();
    let mut preamble = Vec::new();
    let mut fence = None;
    let mut titled = false;
    for raw in md.lines() {
        let line = raw.trim_start();
        let mut literal = fence.is_some() || raw.starts_with("    ") || raw.starts_with('\t');
        if let Some(c @ ('`' | '~')) = line.chars().next() {
            let count = line.chars().take_while(|v| *v == c).count();
            if let Some((marker, len)) = fence {
                if c == marker && count >= len && line[count..].trim().is_empty() {
                    fence = None;
                }
            } else if count >= 3 && !literal {
                fence = Some((c, count));
                literal = true;
            }
        }
        if !literal {
            if let Some(title) = line
                .strip_prefix("# ")
                .filter(|s| !titled && !s.trim().is_empty())
            {
                update_inline(&mut next.title, title);
                titled = true;
                continue;
            }
            if let Some(header) = line.strip_prefix("## ") {
                let (heading, meta) = comment(header, "sc:");
                sections.push(Section {
                    heading: scene_title(heading),
                    meta,
                    ..Default::default()
                });
                continue;
            }
            if let Some(section) = sections.last_mut() {
                if let Some((done, tag)) = shot_prefix(line) {
                    let b = bullet(done, tag).ok_or("Incomplete shot tag in Markdown")?;
                    section.shots.push(b);
                    continue;
                }
                if !comment(line, "sh:").1.is_empty() || line.contains("<!-- sh:") {
                    return Err("Incomplete shot tag in Markdown".into());
                }
            } else {
                let (_, meta) = comment(line, "krono-script:");
                if !meta.is_empty() {
                    if let Some(rate) = value(meta, "wpm").and_then(|s| s.parse::<u32>().ok()) {
                        next.wpm = clamp_wpm(rate);
                    }
                    if let Some(target) = value(meta, "target").and_then(|s| s.parse().ok()) {
                        next.brief.target_sec = target;
                    }
                    if let Some(stage) = value(meta, "stage")
                        .and_then(|s| ProductionStage::ALL.into_iter().find(|v| enum_key(v) == s))
                    {
                        next.brief.stage = stage;
                    }
                    continue;
                }
                if let Some(v) = line
                    .strip_prefix("> **Logline:**")
                    .or_else(|| line.strip_prefix("> **Идея:**"))
                {
                    update_inline(&mut next.brief.logline, v);
                    continue;
                }
                if let Some(v) = line
                    .strip_prefix("> **Thumbnail:**")
                    .or_else(|| line.strip_prefix("> **Обложка:**"))
                {
                    update_inline(&mut next.brief.thumbnail_idea, v);
                    continue;
                }
            }
        }
        if let Some(section) = sections.last_mut() {
            section.lines.push(raw);
        } else {
            preamble.push(raw);
        }
    }
    if sections.is_empty() {
        next.md_preamble.clear();
        let speech = prose(&preamble);
        if !speech.is_empty() {
            if next.scenes.is_empty() {
                next.scenes.push(Scene {
                    id: next.next_scene_id(),
                    ..Default::default()
                });
            }
            next.scenes[0].speech = speech;
        }
    } else {
        next.md_preamble = prose(&preamble);
        let mut reserved = HashSet::new();
        let mut reserved_shots = HashSet::new();
        let mut claimed_titles = HashSet::new();
        for section in &sections {
            let id = value(section.meta, "sc").map(decode);
            if !doc.scenes.iter().any(|s| Some(&s.id) == id.as_ref()) {
                claimed_titles.insert(section.heading);
            }
            if id.is_some_and(|id| !reserved.insert(id))
                || section
                    .shots
                    .iter()
                    .filter_map(|b| b.id.as_ref())
                    .any(|id| !reserved_shots.insert(id.clone()))
            {
                return Err("Duplicate scene or shot id in Markdown".into());
            }
        }
        let mut ids = doc.scenes.iter().map(|s| s.id.clone()).collect();
        let mut shots: BTreeMap<_, _> = doc
            .scenes
            .iter()
            .flat_map(|s| &s.shots)
            .map(|s| (s.id.clone(), s))
            .collect();
        let mut shot_ids = shots.keys().cloned().collect();
        let mut matched = HashSet::new();
        next.scenes.clear();
        for (sec_idx, section) in sections.into_iter().enumerate() {
            let meta = section.meta;
            let id = value(meta, "sc").map(decode);
            let available = doc.scenes.iter().filter(|s| !matched.contains(&s.id));
            let old = available
                .clone()
                .find(|s| Some(&s.id) == id.as_ref())
                .or_else(|| {
                    let mut named = available.filter(|s| {
                        !reserved.contains(&s.id) && inline(&s.title).trim() == section.heading
                    });
                    let first = named.next()?;
                    named.next().is_none().then_some(first)
                })
                .or_else(|| {
                    doc.scenes.get(sec_idx).filter(|s| {
                        id.is_none()
                            && !reserved.contains(&s.id)
                            && !matched.contains(&s.id)
                            && !claimed_titles.contains(inline(&s.title).trim())
                    })
                });
            let mut scene = old.cloned().unwrap_or_else(|| Scene {
                id: fresh("sc", &mut ids),
                ..Default::default()
            });
            matched.insert(scene.id.clone());
            update_inline(&mut scene.title, section.heading);
            if let Some(act) = value(meta, "act") {
                scene.act = decode(act);
            }
            if let Some(status) = value(meta, "status")
                .and_then(|s| SceneStatus::ALL.into_iter().find(|v| enum_key(v) == s))
            {
                scene.status = status;
            }
            if let Some(dur) = value(meta, "dur") {
                if dur == "auto" {
                    scene.auto_duration = true;
                } else if let Some(t) = dur.strip_prefix("manual:").and_then(|s| s.parse().ok()) {
                    scene.auto_duration = false;
                    scene.duration_sec = t;
                }
            }
            let speech = prose(&section.lines);
            if prose(&scene.speech.lines().collect::<Vec<_>>()) != speech {
                scene.speech = speech;
            }
            let original = std::mem::take(&mut scene.shots);
            for (idx, b) in section.shots.into_iter().enumerate() {
                let prior = b.id.as_ref().and_then(|id| shots.remove(id)).or_else(|| {
                    let free =
                        |sh: &&Shot| !reserved_shots.contains(&sh.id) && shots.contains_key(&sh.id);
                    let candidate = original
                        .iter()
                        .filter(free)
                        .find(|s| inline(&s.note).trim() == b.note)
                        .or_else(|| original.get(idx).filter(free))?;
                    shots.remove(&candidate.id)
                });
                let mut sh = prior.cloned().unwrap_or_else(|| Shot {
                    id: fresh("sh", &mut shot_ids),
                    ..Default::default()
                });
                sh.kind = b.kind;
                update_inline(&mut sh.note, b.note);
                if let Some(done) = b.done {
                    sh.done = done;
                }
                if let Some(cam) = b.camera {
                    sh.camera = cam;
                }
                if let Some(audio) = b.audio {
                    sh.audio = audio;
                }
                scene.shots.push(sh);
            }
            next.scenes.push(scene);
        }
    }
    if next == *doc {
        return Ok(false);
    }
    *doc = next;
    Ok(true)
}

/// 导出转换到 markdown。
pub fn export_to_markdown(doc: &StoryboardDoc) -> String {
    let mut out = String::new();
    let title = if doc.title.trim().is_empty() {
        "Untitled Script"
    } else {
        doc.title.trim()
    };
    let total = total_duration_sec(doc);
    out.push_str(&format!("# {title}\n\n"));
    out.push_str(&format!(
        "Total: {} · {} scenes · {} WPM\n\n",
        format_duration_mmss(total),
        doc.scenes.len(),
        clamp_wpm(doc.wpm)
    ));

    let timecodes = compute_timecodes(doc);
    for (idx, (sc, (start, end))) in doc.scenes.iter().zip(timecodes).enumerate() {
        let sc_title = if sc.title.trim().is_empty() {
            format!("Scene {}", idx + 1)
        } else {
            sc.title.trim().to_string()
        };
        out.push_str(&format!(
            "## {} – {} · {sc_title}\n\n",
            format_timecode_compact(start),
            format_timecode_compact(end),
        ));
        for sh in &sc.shots {
            let tag = shot_kind_tag(sh.kind);
            let note = sh.note.trim();
            if note.is_empty() {
                out.push_str(&format!("- **[{tag}]**\n"));
            } else {
                out.push_str(&format!("- **[{tag}]** {note}\n"));
            }
        }
        if !sc.shots.is_empty() {
            out.push('\n');
        }
        let speech = sc.speech.trim();
        if !speech.is_empty() {
            out.push_str(speech);
            out.push_str("\n\n");
        }
    }
    out
}

/// 常量：分镜 MD PROJECTION V2。
pub const STORYBOARD_MD_PROJECTION_V2: &str = "v2";

/// 判断是否 v1 editable markdown。
pub fn is_v1_editable_markdown(md: &str) -> bool {
    md.contains("<!-- krono-script: v1") || md.contains("<!-- sc:")
}

/// Half-open character ranges, excluding layout newlines added by the projection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CleanMarkdownSceneSpan {
    pub scene_id: String,
    pub heading_char_start: usize,
    pub heading_char_end: usize,
    pub body_char_start: usize,
    pub body_char_end: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// 结构体：Clean Markdown Projection。
pub struct CleanMarkdownProjection {
    pub markdown: String,
    pub spans: Vec<CleanMarkdownSceneSpan>,
}

/// project clean markdown。
pub fn project_clean_markdown(doc: &StoryboardDoc) -> CleanMarkdownProjection {
    let mut markdown = format!("# {}\n", inline(&doc.title).trim());
    if !doc.md_preamble.trim().is_empty() {
        let _ = writeln!(
            markdown,
            "\n{}",
            prose(&doc.md_preamble.lines().collect::<Vec<_>>())
        );
    }
    let mut spans = Vec::with_capacity(doc.scenes.len());
    let mut offset = markdown.chars().count();
    for scene in &doc.scenes {
        let heading = format!("## {}", inline(&scene.title).trim());
        let _ = writeln!(markdown, "\n{heading}");
        let heading_char_start = offset + 1;
        let heading_char_end = heading_char_start + heading.chars().count();
        let body_char_start = heading_char_end + 1 + usize::from(!scene.speech.is_empty());
        let body_char_end = body_char_start + scene.speech.chars().count();
        offset = body_char_end;
        if !scene.speech.is_empty() {
            markdown.push('\n');
            markdown.push_str(&scene.speech);
            if !scene.speech.ends_with('\n') {
                markdown.push('\n');
                offset += 1;
            }
        }
        spans.push(CleanMarkdownSceneSpan {
            scene_id: scene.id.clone(),
            heading_char_start,
            heading_char_end,
            body_char_start,
            body_char_end,
        });
    }
    CleanMarkdownProjection { markdown, spans }
}

/// 转换到 clean markdown。
pub fn to_clean_markdown(doc: &StoryboardDoc) -> String {
    project_clean_markdown(doc).markdown
}

#[derive(Clone, Debug, PartialEq, Eq)]
/// 枚举：Clean Markdown Patch 错误。
pub enum CleanMarkdownPatchError {
    EmptyDocument,
    MissingHeadingsWouldCollapseScenes,
    WouldDropScenesWithMedia { dropped_titles: Vec<String> },
}

impl std::fmt::Display for CleanMarkdownPatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyDocument => f.write_str("Empty Markdown would erase the storyboard"),
            Self::MissingHeadingsWouldCollapseScenes => {
                f.write_str("Missing ## headings would collapse multiple scenes")
            }
            Self::WouldDropScenesWithMedia { dropped_titles } => {
                write!(
                    f,
                    "Would drop scenes with media: {}",
                    dropped_titles.join(", ")
                )
            }
        }
    }
}

impl std::error::Error for CleanMarkdownPatchError {}

#[derive(Default)]
struct CleanSection {
    title: String,
    speech: String,
}

fn parse_clean_markdown(md: &str) -> (Option<&str>, String, Vec<CleanSection>) {
    let mut title = None;
    let mut preamble = String::new();
    let mut sections: Vec<CleanSection> = Vec::new();
    let mut lines = Vec::new();
    let mut fence = None;
    for line in md.lines() {
        let text = line.trim_start_matches(' ');
        if line.len() - text.len() <= 3 {
            if let Some(mark @ ('`' | '~')) = text.chars().next() {
                let rest = text.trim_start_matches(mark);
                let len = text.len() - rest.len();
                match fence {
                    Some((ch, n)) if ch == mark && len >= n && rest.trim().is_empty() => {
                        fence = None;
                    }
                    None if len >= 3 => fence = Some((mark, len)),
                    _ => {}
                }
            }
            if fence.is_none() {
                if let Some(name) = text
                    .strip_prefix("## ")
                    .or_else(|| (text == "##").then_some(""))
                {
                    if let Some(last) = sections.last_mut() {
                        last.speech = prose(&lines);
                    } else {
                        preamble = prose(&lines);
                    }
                    lines.clear();
                    sections.push(CleanSection {
                        title: name.trim().into(),
                        ..Default::default()
                    });
                    continue;
                }
                if sections.is_empty() && title.is_none() {
                    if let Some(name) = text.strip_prefix("# ") {
                        title = Some(name.trim());
                        continue;
                    }
                }
            }
        }
        lines.push(line);
    }
    if let Some(last) = sections.last_mut() {
        last.speech = prose(&lines);
    } else {
        preamble = prose(&lines);
    }
    (title, preamble, sections)
}

// Compute a suffix LCS, keeping only one row of lengths and the traceback directions.
fn title_anchors(old: &[String], new: &[String]) -> Vec<(usize, usize)> {
    let mut anchors = Vec::new();
    let prefix = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    anchors.extend((0..prefix).map(|i| (i, i)));
    let mut lengths = vec![0usize; new.len() + 1];
    let mut skip_old = vec![vec![false; new.len() - prefix]; old.len() - prefix];
    for i in (prefix..old.len()).rev() {
        let mut diagonal = 0;
        for j in (prefix..new.len()).rev() {
            let below = lengths[j];
            if old[i] == new[j] {
                lengths[j] = diagonal + 1;
            } else if below > lengths[j + 1] {
                skip_old[i - prefix][j - prefix] = true;
            } else {
                lengths[j] = lengths[j + 1];
            }
            diagonal = below;
        }
    }
    let (mut i, mut j) = (prefix, prefix);
    while i < old.len() && j < new.len() {
        if old[i] == new[j] {
            anchors.push((i, j));
            i += 1;
            j += 1;
        } else if skip_old[i - prefix][j - prefix] {
            i += 1;
        } else {
            j += 1;
        }
    }
    anchors
}

fn match_clean_sections(base: &[Scene], edits: &[CleanSection]) -> Vec<Option<usize>> {
    let old: Vec<_> = base
        .iter()
        .map(|s| inline(&s.title).trim().to_lowercase())
        .collect();
    let new: Vec<_> = edits.iter().map(|s| s.title.to_lowercase()).collect();
    let anchors = title_anchors(&old, &new);
    let mut used = vec![false; base.len()];
    let mut matched = vec![None; edits.len()];
    for &(i, j) in &anchors {
        used[i] = true;
        matched[j] = Some(i);
    }
    // Recover moves across anchors before assigning any remaining renames by position.
    for (j, name) in new.iter().enumerate() {
        if matched[j].is_none() {
            if let Some(i) = (0..base.len()).find(|&i| !used[i] && old[i] == *name) {
                used[i] = true;
                matched[j] = Some(i);
            }
        }
    }
    let words = |text: &str| {
        text.split_whitespace()
            .map(str::to_lowercase)
            .collect::<HashSet<_>>()
    };
    let available: Vec<_> = base
        .iter()
        .enumerate()
        .filter(|(i, _)| !used[*i])
        .map(|(i, s)| (i, words(&s.speech)))
        .collect();
    let mut candidates = Vec::new();
    for (j, section) in edits.iter().enumerate() {
        if matched[j].is_some() || section.speech.is_empty() {
            continue;
        }
        let b = words(&section.speech);
        for (i, a) in &available {
            let common = a.intersection(&b).count();
            let score = if base[*i].speech.trim() == section.speech.trim() {
                2.0
            } else {
                common as f64 / (a.len() + b.len() - common) as f64
            };
            if score >= 0.35 {
                candidates.push((score, *i, j));
            }
        }
    }
    candidates.sort_by(|a, b| b.0.total_cmp(&a.0));
    for (_, i, j) in candidates {
        if !used[i] && matched[j].is_none() {
            used[i] = true;
            matched[j] = Some(i);
        }
    }
    let (mut lo, mut start) = (0, 0);
    for (hi, end) in anchors.into_iter().chain([(base.len(), edits.len())]) {
        let mut remaining = (lo..hi).filter(|&i| !used[i]);
        for slot in &mut matched[start..end] {
            if slot.is_none() {
                *slot = remaining.next();
            }
        }
        lo = hi + 1;
        start = end + 1;
    }
    matched
}

/// 应用 clean markdown patch。
pub fn apply_clean_markdown_patch(
    base_doc: &StoryboardDoc,
    edited_md: &str,
    allow_drop_media: bool,
) -> Result<StoryboardDoc, CleanMarkdownPatchError> {
    use CleanMarkdownPatchError::*;
    if edited_md.trim().is_empty() && !base_doc.scenes.is_empty() {
        return Err(EmptyDocument);
    }
    let (title, preamble, sections) = parse_clean_markdown(edited_md);
    let mut next = base_doc.clone();
    if let Some(title) = title {
        update_inline(&mut next.title, title);
    }
    if sections.is_empty() {
        match next.scenes.as_mut_slice() {
            [] => next.md_preamble = preamble,
            [only] => only.speech = preamble,
            _ => return Err(MissingHeadingsWouldCollapseScenes),
        }
        return Ok(next);
    }
    next.md_preamble = preamble;
    let matched = match_clean_sections(&next.scenes, &sections);
    if !allow_drop_media {
        let kept: HashSet<_> = matched.iter().flatten().copied().collect();
        let mut dropped_titles = Vec::new();
        for (i, scene) in next.scenes.iter().enumerate() {
            if !kept.contains(&i)
                && scene.shots.iter().any(|shot| {
                    shot.image_path.is_some()
                        || !shot.note.trim().is_empty()
                        || !shot.camera.trim().is_empty()
                        || !shot.audio.trim().is_empty()
                })
            {
                dropped_titles.push(scene.title.clone());
            }
        }
        if !dropped_titles.is_empty() {
            return Err(WouldDropScenesWithMedia { dropped_titles });
        }
    }
    // Reserve new IDs while every original ID (including removed scenes) is still present.
    let mut result = Vec::with_capacity(sections.len());
    for (section, index) in sections.into_iter().zip(matched) {
        let mut scene = if let Some(i) = index {
            base_doc.scenes[i].clone()
        } else {
            let id = next.next_scene_id();
            next.scenes.push(Scene {
                id: id.clone(),
                ..Default::default()
            });
            Scene {
                id,
                ..Default::default()
            }
        };
        update_inline(&mut scene.title, &section.title);
        scene.speech = section.speech;
        result.push(scene);
    }
    next.scenes = result;
    Ok(next)
}

#[cfg(test)]
#[path = "../tests/unit/krono_core__storyboard__tests.rs"]
mod tests;
