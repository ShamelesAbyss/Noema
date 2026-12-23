use crate::lexicon::LexiconEngine;
use crate::trail::{Discovery, Trail};
use ::rand::Rng;
use macroquad::prelude::{
    draw_circle, draw_circle_lines, draw_line, draw_rectangle, draw_rectangle_lines, draw_text,
    draw_triangle, Color, Vec2,
};
use serde::Deserialize;
use std::collections::HashMap;
#[cfg(any(target_os = "windows", target_os = "macos", target_os = "linux"))]
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WordStyle {
    ArticleTitle,
    SectionHeader,
    BodyText,
    SemanticAccent,
    Hyperlink,
    ListMarker,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WordState {
    InPage,
    Tethered {
        crawler_id: usize,
        limb_idx: usize,
    },
    Plucked {
        timer: f32,
        max_life: f32,
        filled_highlight: bool,
    },
    Vaporized {
        timer: f32,
        respawn_time: f32,
    },
}

#[derive(Clone, Debug)]
pub struct WordToken {
    pub text: String,
    pub clean_word: String,
    pub style: WordStyle,
    pub state: WordState,
    pub home_pos: Vec2,
    pub pos: Vec2,
    pub vel: Vec2,
    pub angle: f32,
    pub ang_vel: f32,
    pub width: f32,
    pub height: f32,
    pub font_size: f32,
    pub shadow_carve: f32,
    pub mutate_flash: f32,
    pub heat: f32,
    pub box_excite: f32,
    pub box_filled: bool,
    pub tether_anchor: Option<Vec2>,
    pub chip_rgb: (f32, f32, f32),
    pub link_target: Option<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct PageParticle {
    pub pos: Vec2,
    pub vel: Vec2,
    pub life: f32,
    pub max_life: f32,
    pub size: f32,
    pub color: (f32, f32, f32),
}

#[derive(Clone, Copy, Debug)]
pub struct PageShockwave {
    pub pos: Vec2,
    pub radius: f32,
    pub max_radius: f32,
    pub life: f32,
    pub max_life: f32,
    pub color: (f32, f32, f32),
}

#[derive(Clone, Debug)]
pub struct InfoboxClickable {
    pub rect_min: Vec2,
    pub rect_max: Vec2,
    pub target_topic: String,
}

pub struct InfoboxWidget {
    pub pos: Vec2,
    pub width: f32,
    pub height: f32,
    pub title: String,
    pub related_topics: Vec<String>,
    pub clickables: Vec<InfoboxClickable>,
}

pub struct InputBoxWidget {
    pub pos: Vec2,
    pub width: f32,
    pub height: f32,
}

#[derive(Deserialize)]
struct MediaWikiResponse {
    query: Option<MediaWikiQuery>,
}

#[derive(Deserialize)]
struct MediaWikiQuery {
    pages: Option<Vec<MediaWikiPage>>,
    search: Option<Vec<MediaWikiSearchHit>>,
}

#[derive(Deserialize)]
struct MediaWikiSearchHit {
    title: Option<String>,
}

#[derive(Deserialize)]
struct MediaWikiPage {
    title: Option<String>,
    extract: Option<String>,
    links: Option<Vec<MediaWikiLink>>,
}

#[derive(Deserialize)]
struct MediaWikiLink {
    title: Option<String>,
}

pub struct FetchedWikiPage {
    pub title: String,
    pub extract: String,
    pub linked_titles: Vec<String>,
}

pub struct WikiBridge {
    req_tx: Sender<(u64, String)>,
    res_rx: Receiver<(u64, Result<FetchedWikiPage, String>)>,
    latest_request_id: u64,
    pub last_status: String,
}

fn encode_query_component(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(byte as char);
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    encoded
}

fn title_api_url(title: &str) -> String {
    let title = title.trim().replace(' ', "_");
    format!(
        "https://en.wikipedia.org/w/api.php?action=query&prop=extracts|links&explaintext=1&pllimit=250&redirects=1&format=json&formatversion=2&titles={}",
        encode_query_component(&title)
    )
}

fn search_api_url(query: &str) -> String {
    format!(
        "https://en.wikipedia.org/w/api.php?action=query&list=search&srsearch={}&srlimit=1&format=json&formatversion=2",
        encode_query_component(query.trim())
    )
}

fn page_from_title_response(
    parsed: MediaWikiResponse,
    requested_title: &str,
) -> Option<FetchedWikiPage> {
    let page = parsed.query?.pages?.into_iter().next()?;
    let title = page.title.unwrap_or_else(|| requested_title.to_string());
    let extract = page.extract.unwrap_or_default();
    if extract.trim().len() <= 60 {
        return None;
    }

    let linked_titles = page
        .links
        .unwrap_or_default()
        .into_iter()
        .filter_map(|link| link.title)
        .filter(|title| !title.contains(':'))
        .collect();

    Some(FetchedWikiPage {
        title,
        extract,
        linked_titles,
    })
}

fn fetch_by_title(agent: &ureq::Agent, target: &str) -> Result<Option<FetchedWikiPage>, String> {
    let response = agent
        .get(&title_api_url(target))
        .call()
        .map_err(|error| format!("Wikipedia title request failed: {error}"))?;
    let parsed = response
        .into_json::<MediaWikiResponse>()
        .map_err(|error| format!("Wikipedia returned invalid article data: {error}"))?;
    Ok(page_from_title_response(parsed, target))
}

fn fetch_wikipedia_article(agent: &ureq::Agent, topic: &str) -> Result<FetchedWikiPage, String> {
    if let Some(page) = fetch_by_title(agent, topic)? {
        return Ok(page);
    }

    let response = agent
        .get(&search_api_url(topic))
        .call()
        .map_err(|error| format!("Wikipedia search failed: {error}"))?;
    let parsed = response
        .into_json::<MediaWikiResponse>()
        .map_err(|error| format!("Wikipedia returned invalid search data: {error}"))?;
    let best_title = parsed
        .query
        .and_then(|query| query.search)
        .and_then(|hits| hits.into_iter().next())
        .and_then(|hit| hit.title)
        .ok_or_else(|| format!("No Wikipedia article found for ‘{topic}’."))?;

    fetch_by_title(agent, &best_title)?
        .ok_or_else(|| format!("Wikipedia did not provide a readable extract for ‘{best_title}’."))
}

impl WikiBridge {
    pub fn new() -> Self {
        let (req_tx, req_rx) = mpsc::channel::<(u64, String)>();
        let (res_tx, res_rx) = mpsc::channel::<(u64, Result<FetchedWikiPage, String>)>();

        thread::spawn(move || {
            let agent = ureq::AgentBuilder::new()
                .timeout(std::time::Duration::from_secs(8))
                .user_agent("NOEMA/0.2.0 (https://github.com/ShamelesAbyss/Noema)")
                .build();

            while let Ok((mut request_id, mut topic)) = req_rx.recv() {
                // Keep only the newest queued navigation; obsolete topics need not be fetched.
                while let Ok((queued_id, queued_topic)) = req_rx.try_recv() {
                    request_id = queued_id;
                    topic = queued_topic;
                }
                let result = fetch_wikipedia_article(&agent, &topic);
                if res_tx.send((request_id, result)).is_err() {
                    break;
                }
            }
        });

        Self {
            req_tx,
            res_rx,
            latest_request_id: 0,
            last_status: "Offline habitat. Tab searches Wikipedia; P opens a featured topic."
                .to_string(),
        }
    }

    pub fn request_topic(&mut self, topic: &str) {
        let cleaned = topic
            .trim()
            .trim_matches(|c: char| !c.is_alphanumeric() && c != '_' && c != '-' && c != ' ');
        if cleaned.is_empty() {
            return;
        }

        self.latest_request_id = self.latest_request_id.wrapping_add(1).max(1);
        self.last_status = format!("Loading Wikipedia article: ‘{cleaned}’…");
        if self
            .req_tx
            .send((self.latest_request_id, cleaned.to_string()))
            .is_err()
        {
            self.last_status = "Wikipedia connection worker stopped unexpectedly.".to_string();
        }
    }
}

pub fn open_url_in_browser(title: &str) {
    let encoded = encode_query_component(&title.trim().replace(' ', "_"));
    let url = format!("https://en.wikipedia.org/wiki/{encoded}");
    #[cfg(target_os = "android")]
    if let Err(err) = open_android_article(&url) {
        eprintln!("NOEMA article browser unavailable: {err}");
    }
    #[cfg(target_os = "windows")]
    {
        let _ = Command::new("cmd").args(["/C", "start", "", &url]).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(&url).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("xdg-open").arg(&url).spawn();
    }
}

#[cfg(target_os = "android")]
fn open_android_article(url: &str) -> jni::errors::Result<()> {
    use jni::objects::{JObject, JValue};
    let (vm, app) = crate::android_host::app_context();
    let mut env = vm.attach_current_thread()?;
    let target = JObject::from(env.new_string(url)?);
    let uri = env
        .call_static_method(
            "android/net/Uri",
            "parse",
            "(Ljava/lang/String;)Landroid/net/Uri;",
            &[JValue::Object(&target)],
        )?
        .l()?;
    let view = JObject::from(env.new_string("android.intent.action.VIEW")?);
    let intent = env.new_object(
        "android/content/Intent",
        "(Ljava/lang/String;Landroid/net/Uri;)V",
        &[JValue::Object(&view), JValue::Object(&uri)],
    )?;
    const FLAG_ACTIVITY_NEW_TASK: i32 = 0x1000_0000;
    env.call_method(
        &intent,
        "addFlags",
        "(I)Landroid/content/Intent;",
        &[JValue::Int(FLAG_ACTIVITY_NEW_TASK)],
    )?;
    let launched = env.call_method(
        app.as_obj(),
        "startActivity",
        "(Landroid/content/Intent;)V",
        &[JValue::Object(&intent)],
    );
    if env.exception_check()? {
        env.exception_clear()?;
    }
    launched?;
    Ok(())
}

pub struct KnowledgeWeb {
    pub current_title: String,
    pub revision: u64,
    pub has_article: bool,
    pub words: Vec<WordToken>,
    pub divider_lines: Vec<(Vec2, Vec2)>,
    pub particles: Vec<PageParticle>,
    pub shockwaves: Vec<PageShockwave>,
    pub infobox: InfoboxWidget,
    pub synthesis_box: InputBoxWidget,
    pub knowledge_links_pos: Vec2,
    pub scroll_limit_y: f32,
    pub source_label: String,
    pub preset_index: usize,
    pub bridge: WikiBridge,
    pub ui_phase: f32,
}

const FEATURED_TOPICS: [&str; 8] = [
    "Centipede",
    "Spider",
    "Insect",
    "Cephalopod",
    "Arthropod",
    "Bioluminescence",
    "Mycorrhizal_network",
    "Cybernetics",
];

impl KnowledgeWeb {
    pub fn new(lexicon: &mut LexiconEngine) -> Self {
        Self::with_bridge(lexicon, WikiBridge::new())
    }

    pub(crate) fn isolated(lexicon: &mut LexiconEngine) -> Self {
        let (req_tx, _) = mpsc::channel();
        let (_, res_rx) = mpsc::channel();
        Self::with_bridge(
            lexicon,
            WikiBridge {
                req_tx,
                res_rx,
                latest_request_id: 0,
                last_status: "Local expedition".into(),
            },
        )
    }

    fn with_bridge(lexicon: &mut LexiconEngine, bridge: WikiBridge) -> Self {
        let mut web = Self {
            current_title: "NOEMA // Awaiting signal".to_string(),
            revision: 0,
            has_article: false,
            words: Vec::new(),
            divider_lines: Vec::new(),
            particles: Vec::with_capacity(350),
            shockwaves: Vec::with_capacity(40),
            infobox: InfoboxWidget {
                pos: Vec2::new(260.0, -450.0),
                width: 315.0,
                height: 610.0,
                title: "Awaiting Wikipedia".to_string(),
                related_topics: Vec::new(),
                clickables: Vec::new(),
            },
            synthesis_box: InputBoxWidget {
                pos: Vec2::new(-530.0, 220.0),
                width: 755.0,
                height: 36.0,
            },
            knowledge_links_pos: Vec2::new(-530.0, 420.0),
            scroll_limit_y: 1100.0,
            source_label: "SYNTHETIC SEED • NOT WIKIPEDIA".to_string(),
            preset_index: 0,
            bridge,
            ui_phase: 0.0,
        };

        web.load_full_wiki_text(
            "NOEMA // Awaiting signal",
            "A synthetic habitat keeps the canvas alive without a network connection. These words are generated for NOEMA; they are not a Wikipedia article. Press Tab to search Wikipedia or P to select a featured topic. Retrieved extracts are labeled by source.",
            Vec::new(),
            lexicon,
        );
        web
    }

    pub fn spawn_burst(&mut self, pos: Vec2, color: (f32, f32, f32), count: usize, speed: f32) {
        if self.particles.len() > 500 {
            return;
        }
        let mut rng = ::rand::thread_rng();
        for _ in 0..count {
            let ang = rng.gen_range(0.0_f32..std::f32::consts::TAU);
            let spd = rng.gen_range(speed * 0.28..speed * 1.15);
            self.particles.push(PageParticle {
                pos,
                vel: Vec2::new(ang.cos() * spd, ang.sin() * spd),
                life: 0.0,
                max_life: rng.gen_range(0.35..1.15),
                size: rng.gen_range(1.6..3.8),
                color,
            });
        }
    }

    pub fn spawn_shockwave(&mut self, pos: Vec2, max_radius: f32, color: (f32, f32, f32)) {
        if self.shockwaves.len() < 28 {
            self.shockwaves.push(PageShockwave {
                pos,
                radius: 8.0,
                max_radius,
                life: 0.0,
                max_life: 0.55,
                color,
            });
        }
    }

    pub fn cycle_preset_article(&mut self, _lexicon: &mut LexiconEngine) {
        self.bridge
            .request_topic(FEATURED_TOPICS[self.preset_index]);
        self.preset_index = (self.preset_index + 1) % FEATURED_TOPICS.len();
    }

    fn populate_infobox_metadata(&mut self, title: &str, linked_titles: &[String]) {
        self.infobox.title = title.to_string();
        self.infobox.related_topics = linked_titles
            .iter()
            .filter(|topic| !topic.trim().is_empty())
            .take(32)
            .cloned()
            .collect();
    }

    pub fn load_full_wiki_text(
        &mut self,
        title: &str,
        extract: &str,
        linked_titles: Vec<String>,
        lexicon: &mut LexiconEngine,
    ) {
        self.revision = self.revision.wrapping_add(1);
        self.words.clear();
        self.divider_lines.clear();
        self.current_title = title.to_string();
        lexicon.ingest_corpus(extract);
        self.populate_infobox_metadata(title, &linked_titles);

        let link_lookup: HashMap<String, String> = linked_titles
            .iter()
            .map(|title| (title.to_lowercase(), title.clone()))
            .collect();

        // Main article column sits cleanly on the left; Infobox sits on the right without collision
        let left_margin = -530.0_f32;
        let max_width = 755.0_f32;
        let mut y = -440.0_f32;

        // Primary Title
        self.push_line_tokens(
            title,
            left_margin,
            &mut y,
            max_width,
            WordStyle::ArticleTitle,
        );
        self.divider_lines.push((
            Vec2::new(left_margin, y - 4.0),
            Vec2::new(left_margin + max_width, y - 4.0),
        ));
        y += 18.0;

        let mut placed_synthesis_box = false;
        let mut paragraph_count = 0usize;

        for raw_line in extract.lines() {
            let line = raw_line.trim();
            if line.is_empty() {
                continue;
            }
            if self.words.len() > 2300 {
                break;
            }

            if line.starts_with("==") && line.ends_with("==") {
                let clean = line.trim_matches('=').trim();
                y += 18.0;
                self.push_line_tokens(
                    clean,
                    left_margin,
                    &mut y,
                    max_width,
                    WordStyle::SectionHeader,
                );
                self.divider_lines.push((
                    Vec2::new(left_margin, y - 2.0),
                    Vec2::new(left_margin + max_width, y - 2.0),
                ));
                y += 10.0;
            } else if line.starts_with("•")
                || line.starts_with("* ")
                || line.starts_with("- ")
                || (line.len() > 2
                    && line.chars().next().unwrap().is_ascii_digit()
                    && line.chars().nth(1) == Some('.'))
            {
                self.push_list_item(
                    line,
                    left_margin + 26.0,
                    &mut y,
                    max_width - 36.0,
                    &link_lookup,
                );
            } else {
                self.push_full_wiki_paragraph(line, left_margin, &mut y, max_width, &link_lookup);
                y += 14.0;

                paragraph_count += 1;
                if paragraph_count == 1 && !placed_synthesis_box {
                    y += 4.0;
                    self.synthesis_box.pos = Vec2::new(left_margin, y);
                    y += 52.0;
                    placed_synthesis_box = true;
                }
            }
        }

        if !placed_synthesis_box {
            self.synthesis_box.pos = Vec2::new(left_margin, y);
            y += 52.0;
        }

        // Position the Wikipedia source-link constellation below the main text
        y += 16.0;
        self.knowledge_links_pos = Vec2::new(left_margin, y);
        y += 95.0;

        if !linked_titles.is_empty() {
            y += 12.0;
            self.push_line_tokens(
                "Article links (source index)",
                left_margin,
                &mut y,
                max_width,
                WordStyle::SectionHeader,
            );
            self.divider_lines.push((
                Vec2::new(left_margin, y - 2.0),
                Vec2::new(left_margin + max_width, y - 2.0),
            ));
            y += 14.0;

            let mut x = left_margin;
            for link_title in linked_titles.iter().take(28) {
                let est_w = (link_title.chars().count() as f32 * 18.0 * 0.49) + 12.0;
                if x + est_w > left_margin + max_width && x > left_margin {
                    x = left_margin;
                    y += 28.0;
                }
                let w = self.push_single_token(
                    link_title,
                    Vec2::new(x, y),
                    18.0,
                    WordStyle::Hyperlink,
                    Some(link_title.clone()),
                );
                x += w + 22.0;
            }
        }
        self.scroll_limit_y = (y + 240.0).max(1100.0);
    }

    pub fn load_full_wiki_article(&mut self, page: FetchedWikiPage, lexicon: &mut LexiconEngine) {
        self.load_full_wiki_text(&page.title, &page.extract, page.linked_titles, lexicon);
        self.source_label = "WIKIPEDIA API EXTRACT".to_string();
        self.has_article = true;
    }

    fn push_list_item(
        &mut self,
        text: &str,
        start_x: f32,
        y: &mut f32,
        max_width: f32,
        link_lookup: &HashMap<String, String>,
    ) {
        let font_size = 18.5_f32;
        let line_height = 26.0_f32;
        let mut x = start_x;

        for (i, raw) in text.split_whitespace().enumerate() {
            let clean = raw
                .trim_matches(|c: char| !c.is_alphanumeric() && c != '-')
                .to_string();
            let lower = clean.to_lowercase();

            let source_link = link_lookup.get(&lower).cloned();
            let (style, link) = if i == 0 && (raw == "•" || raw.ends_with('.')) {
                (WordStyle::ListMarker, None)
            } else if source_link.is_some() {
                (WordStyle::Hyperlink, source_link)
            } else if clean.len() >= 7 && i % 5 == 2 {
                (WordStyle::SemanticAccent, None)
            } else {
                (WordStyle::BodyText, None)
            };

            let est_w = (raw.len() as f32 * font_size * 0.49) + 4.0;
            if x + est_w > start_x + max_width && x > start_x {
                x = start_x + 22.0;
                *y += line_height;
            }
            let w = self.push_single_token(raw, Vec2::new(x, *y), font_size, style, link);
            x += w + 7.5;
        }
        *y += line_height + 2.0;
    }

    fn push_line_tokens(
        &mut self,
        text: &str,
        start_x: f32,
        y: &mut f32,
        max_width: f32,
        style: WordStyle,
    ) {
        let font_size = if style == WordStyle::ArticleTitle {
            28.0_f32
        } else {
            24.0_f32
        };
        let mut x = start_x;
        for raw in text.split_whitespace() {
            let est_w = (raw.len() as f32 * font_size * 0.50) + 6.0;
            if x + est_w > start_x + max_width && x > start_x {
                x = start_x;
                *y += font_size * 1.35;
            }
            let w = self.push_single_token(raw, Vec2::new(x, *y), font_size, style, None);
            x += w + 9.0;
        }
        *y += font_size * 1.4;
    }

    fn push_full_wiki_paragraph(
        &mut self,
        text: &str,
        start_x: f32,
        y: &mut f32,
        max_width: f32,
        link_lookup: &HashMap<String, String>,
    ) {
        let font_size = 19.0_f32;
        let line_height = 27.5_f32;
        let mut x = start_x;

        for (i, raw) in text.split_whitespace().enumerate() {
            let clean = raw
                .trim_matches(|c: char| !c.is_alphanumeric() && c != '-')
                .to_string();
            let lower = clean.to_lowercase();

            let source_link = link_lookup.get(&lower).cloned();
            let (style, link) = if source_link.is_some() {
                (WordStyle::Hyperlink, source_link)
            } else if clean.len() >= 6 && i % 9 == 0 {
                (WordStyle::SemanticAccent, None)
            } else {
                (WordStyle::BodyText, None)
            };

            let est_w = (raw.len() as f32 * font_size * 0.49) + 4.0;
            if x + est_w > start_x + max_width && x > start_x {
                x = start_x;
                *y += line_height;
            }
            let w = self.push_single_token(raw, Vec2::new(x, *y), font_size, style, link);
            x += w + 8.0;
        }
        *y += line_height;
    }

    fn push_single_token(
        &mut self,
        display_text: &str,
        top_left: Vec2,
        font_size: f32,
        style: WordStyle,
        link_target: Option<String>,
    ) -> f32 {
        let width = (display_text.len() as f32 * font_size * 0.49).max(12.0);
        let height = font_size * 1.15;
        let center = Vec2::new(top_left.x + width * 0.5, top_left.y - height * 0.35);
        let clean_word = display_text
            .trim_matches(|c: char| !c.is_alphanumeric() && c != '-')
            .to_string();

        self.words.push(WordToken {
            text: display_text.to_string(),
            clean_word,
            style,
            state: WordState::InPage,
            home_pos: center,
            pos: center,
            vel: Vec2::ZERO,
            angle: 0.0,
            ang_vel: 0.0,
            width,
            height,
            font_size,
            shadow_carve: 0.0,
            mutate_flash: 0.0,
            heat: 0.0,
            box_excite: 0.0,
            box_filled: false,
            tether_anchor: None,
            chip_rgb: (0.45, 0.92, 0.55),
            link_target,
        });
        width
    }

    pub fn open_cached(&mut self, page: Discovery, lexicon: &mut LexiconEngine) {
        self.load_full_wiki_article(
            FetchedWikiPage {
                title: page.title,
                extract: page.extract,
                linked_titles: page.linked_titles,
            },
            lexicon,
        );
        self.source_label = "CACHED WIKIPEDIA EXTRACT".into();
        self.bridge.last_status =
            "Offline replay of a cached extract. O opens the source page.".into();
    }

    pub fn poll_bridge(&mut self, lexicon: &mut LexiconEngine, trail: &mut Trail) -> bool {
        let mut loaded_new = false;
        while let Ok((request_id, result)) = self.bridge.res_rx.try_recv() {
            if request_id != self.bridge.latest_request_id {
                continue;
            }
            match result {
                Ok(page) => {
                    let arrived_from = self.has_article.then(|| self.current_title.clone());
                    trail.record(Discovery {
                        title: page.title.clone(),
                        extract: page.extract.clone(),
                        linked_titles: page.linked_titles.clone(),
                        retrieved_unix: crate::persistence::unix_timestamp_now(),
                        arrived_from,
                    });
                    self.bridge.last_status = format!(
                        "Active Wikipedia article: '{}' | O opens the source page",
                        page.title
                    );
                    self.load_full_wiki_article(page, lexicon);
                    loaded_new = true;
                }
                Err(error) => {
                    let detail: String = error.chars().take(92).collect();
                    self.bridge.last_status = format!("Wikipedia unavailable: {detail}");
                }
            }
        }
        loaded_new
    }

    pub fn update_words(&mut self, dt: f32, mouse_world: Vec2, mouse_vel: Vec2) {
        let dt_c = dt.min(0.033);
        self.ui_phase += dt_c * 2.2;
        let mouse_speed = mouse_vel.length();

        for p in &mut self.particles {
            p.life += dt_c;
            p.pos += p.vel * dt_c;
            p.vel *= (1.0 - dt_c * 2.5).max(0.0);
        }
        self.particles.retain(|p| p.life < p.max_life);

        for sw in &mut self.shockwaves {
            sw.life += dt_c;
            let prog = (sw.life / sw.max_life).clamp(0.0, 1.0);
            sw.radius = sw.max_radius * (1.0 - (1.0 - prog).powi(3));
        }
        self.shockwaves.retain(|sw| sw.life < sw.max_life);

        for w in &mut self.words {
            w.shadow_carve = (w.shadow_carve - dt_c * 0.48).max(0.0);
            w.mutate_flash = (w.mutate_flash - dt_c * 1.8).max(0.0);
            w.heat = (w.heat - dt_c * 1.2).max(0.0);
            w.box_excite = (w.box_excite - dt_c * 0.65).max(0.0);
            if w.box_excite <= 0.05 {
                w.tether_anchor = None;
            }

            match &mut w.state {
                WordState::InPage => {
                    w.pos = w.pos.lerp(w.home_pos, (dt_c * 9.0).min(1.0));
                    w.angle *= 1.0 - dt_c * 9.0;
                }
                WordState::Tethered { .. } => {}
                WordState::Plucked {
                    timer, max_life, ..
                } => {
                    *timer += dt_c;
                    w.pos += w.vel * dt_c;
                    w.vel *= (1.0 - dt_c * 1.4).max(0.0);
                    w.angle += w.ang_vel * dt_c;
                    w.ang_vel *= (1.0 - dt_c * 1.3).max(0.0);
                    if w.pos.distance(mouse_world) < 48.0 && mouse_speed > 20.0 {
                        w.vel += (w.pos - mouse_world).normalize_or_zero()
                            * (mouse_speed * 0.38).min(220.0);
                        w.ang_vel += 2.2;
                    }
                    if *timer >= *max_life {
                        w.pos = w.pos.lerp(w.home_pos, (dt_c * 4.8).min(1.0));
                        if w.pos.distance(w.home_pos) < 4.0 {
                            w.pos = w.home_pos;
                            w.angle = 0.0;
                            w.state = WordState::InPage;
                        }
                    }
                }
                WordState::Vaporized {
                    timer,
                    respawn_time,
                } => {
                    *timer += dt_c;
                    if *timer >= *respawn_time {
                        w.pos = w.home_pos;
                        w.angle = 0.0;
                        w.heat = 0.0;
                        w.state = WordState::InPage;
                    }
                }
            }
        }
    }

    pub fn check_hyperlink_click(
        &mut self,
        click_world: Vec2,
        open_external_browser: bool,
    ) -> bool {
        // 1. Check clickable items inside the Right Infobox & Bottom Cladogram
        for item in &self.infobox.clickables {
            if click_world.x >= item.rect_min.x
                && click_world.x <= item.rect_max.x
                && click_world.y >= item.rect_min.y
                && click_world.y <= item.rect_max.y
            {
                let topic = item.target_topic.clone();
                self.bridge.request_topic(&topic);
                if open_external_browser {
                    open_url_in_browser(&topic);
                }
                return true;
            }
        }

        // 2. Only titles explicitly returned by Wikipedia are navigable from article text.
        let mut clicked_topic: Option<String> = None;
        for word in &self.words {
            if let Some(target) = &word.link_target {
                if (click_world.x - word.pos.x).abs() <= word.width * 0.56 + 5.0
                    && (click_world.y - word.pos.y).abs() <= word.height * 0.68 + 5.0
                {
                    clicked_topic = Some(target.clone());
                    break;
                }
            }
        }

        if let Some(topic) = clicked_topic {
            self.bridge.request_topic(&topic);
            if open_external_browser {
                open_url_in_browser(&topic);
            }
            return true;
        }
        false
    }

    pub fn draw(
        &mut self,
        lexicon: &LexiconEngine,
        primary_rgb: (f32, f32, f32),
        view: Option<crate::visual::View>,
    ) {
        self.infobox.clickables.clear();

        // 1. Section Divider Lines
        for &(a, b) in &self.divider_lines {
            draw_line(a.x, a.y, b.x, b.y, 1.0, Color::new(0.22, 0.22, 0.26, 0.85));
        }

        // 2. Source-linked article navigator with explicitly synthetic NOEMA biology
        self.draw_article_links_panel(primary_rgb);

        // 3. Bottom Phylogenetic Cladogram Widget (matching reference screenshot 002455.jpg)
        self.draw_article_link_map(primary_rgb);

        // 4. Live Lexicon Synthesis Box
        let bx = self.synthesis_box.pos.x;
        let by = self.synthesis_box.pos.y;
        let bw = self.synthesis_box.width;
        let bh = self.synthesis_box.height;
        draw_text(
            "NOEMA SYNTHESIS // GENERATED FROM THE ARTICLE CORPUS",
            bx,
            by - 7.0,
            11.0,
            Color::new(0.64, 0.69, 0.82, 0.9),
        );
        draw_rectangle(bx, by, bw, bh, Color::new(0.015, 0.015, 0.02, 0.96));
        draw_rectangle_lines(bx, by, bw, bh, 1.0, Color::new(0.18, 0.18, 0.22, 0.90));
        let synth_display = truncate_str(&lexicon.live_composition, 78);
        draw_text(
            &synth_display,
            bx + 12.0,
            by + 24.0,
            18.0,
            Color::new(0.92, 0.92, 0.95, 0.96),
        );
        // Glowing cursor block at the end of the synthesis text
        let cursor_x = bx + 16.0 + (synth_display.len() as f32 * 18.0 * 0.48).min(bw - 26.0);
        if (self.ui_phase * 2.0).sin() > -0.2 {
            draw_rectangle(
                cursor_x,
                by + 9.0,
                8.0,
                18.0,
                Color::new(primary_rgb.0, primary_rgb.1, primary_rgb.2, 0.95),
            );
        }

        // 5. Render In-Page Words, Shadow Carve, & In-Page Highlight Boxes
        for w in &self.words {
            if view.is_some_and(|v| {
                let pad = (w.width + w.height) * 0.76 + 39.0;
                let local = !v.around(w.pos, pad) && !v.around(w.home_pos, pad);
                local && !(w.box_excite > 0.12 && w.tether_anchor.is_some())
            }) {
                continue;
            }

            match w.state {
                WordState::InPage => {
                    // Deep organic shadow carve under/behind the creature, matching 002439.jpg & 002455.jpg
                    let vis = if w.box_excite > 0.15 {
                        1.0
                    } else {
                        (1.0 - w.shadow_carve * 0.84).clamp(0.15, 1.0)
                    };

                    // Draw neural tether from boxed in-page word to the creature
                    if w.box_excite > 0.12 {
                        let (cr, cg, cb) = w.chip_rgb;
                        let box_alpha = w.box_excite.clamp(0.0, 1.0);
                        if let Some(anchor) = w.tether_anchor {
                            draw_line(
                                w.pos.x,
                                w.pos.y,
                                anchor.x,
                                anchor.y,
                                1.15,
                                Color::new(cr, cg, cb, 0.62 * box_alpha),
                            );
                        }

                        let pad_w = w.width + 8.0;
                        let pad_h = w.height + 5.0;
                        let rx = w.pos.x - pad_w * 0.5;
                        let ry = w.pos.y - pad_h * 0.48;

                        if w.box_filled {
                            // Solid bright block with crisp dark text (like the yellow/green blocks in 002439.jpg)
                            draw_rectangle(
                                rx,
                                ry,
                                pad_w,
                                pad_h,
                                Color::new(cr, cg, cb, 0.94 * box_alpha),
                            );
                            draw_text(
                                &w.text,
                                w.pos.x - w.width * 0.5,
                                w.pos.y + w.height * 0.34,
                                w.font_size,
                                Color::new(0.02, 0.02, 0.03, 0.98),
                            );
                            continue;
                        } else {
                            // Crisp outlined box around the word in-page
                            draw_rectangle(
                                rx,
                                ry,
                                pad_w,
                                pad_h,
                                Color::new(cr * 0.25, cg * 0.25, cb * 0.25, 0.35 * box_alpha),
                            );
                            draw_rectangle_lines(
                                rx,
                                ry,
                                pad_w,
                                pad_h,
                                1.3,
                                Color::new(cr, cg, cb, 0.92 * box_alpha),
                            );
                        }
                    }

                    let mut base_col = match w.style {
                        WordStyle::ArticleTitle | WordStyle::SectionHeader => {
                            Color::new(0.25, 1.0, 0.88, vis.max(0.85))
                        }
                        WordStyle::ListMarker => Color::new(1.0, 0.35, 0.78, vis),
                        WordStyle::BodyText => {
                            if w.mutate_flash > 0.05 {
                                Color::new(
                                    (0.55 + primary_rgb.0 * 0.45).clamp(0.0, 1.0),
                                    (0.55 + primary_rgb.1 * 0.45).clamp(0.0, 1.0),
                                    (0.55 + primary_rgb.2 * 0.45).clamp(0.0, 1.0),
                                    1.0,
                                )
                            } else {
                                Color::new(0.50, 0.90, 1.0, vis)
                            }
                        }
                        WordStyle::SemanticAccent => {
                            // Warm coral/salmon biological highlight matching 002439.jpg
                            Color::new(1.0, 0.38, 0.72, (vis + 0.15).min(1.0))
                        }
                        WordStyle::Hyperlink => {
                            // Crisp periwinkle/indigo Wikipedia dark-mode link color
                            Color::new(0.70, 0.50, 1.0, (vis + 0.12).min(1.0))
                        }
                    };

                    if w.heat > 0.02 {
                        base_col.r = (base_col.r + w.heat * 0.85).min(1.0);
                        base_col.g = (base_col.g + w.heat * 0.35).min(1.0);
                        base_col.a = 1.0;
                    }

                    let y_offset = w.height * 0.36;
                    // A restrained halo keeps source text crisp while making the habitat luminous.
                    if matches!(
                        w.style,
                        WordStyle::ArticleTitle | WordStyle::SectionHeader | WordStyle::Hyperlink
                    ) {
                        for (dx, dy) in [(-1.2, 0.), (1.2, 0.), (0., -1.2), (0., 1.2)] {
                            draw_text(
                                &w.text,
                                w.pos.x - w.width * 0.5 + dx,
                                w.pos.y + y_offset + dy,
                                w.font_size,
                                Color::new(base_col.r, base_col.g, base_col.b, base_col.a * 0.16),
                            );
                        }
                    }

                    draw_text(
                        &w.text,
                        w.pos.x - w.width * 0.5,
                        w.pos.y + y_offset,
                        w.font_size,
                        base_col,
                    );
                }
                WordState::Vaporized { timer, .. } => {
                    let glow = (1.0 - (timer * 0.35)).max(0.15);
                    draw_line(
                        w.home_pos.x - w.width * 0.45,
                        w.home_pos.y + 4.0,
                        w.home_pos.x + w.width * 0.45,
                        w.home_pos.y + 4.0,
                        1.6,
                        Color::new(0.95, 0.35, 0.18, glow * 0.65),
                    );
                }
                _ => {
                    // Subtle dark slot left behind when a word is plucked out of the paragraph
                    draw_rectangle(
                        w.home_pos.x - w.width * 0.5,
                        w.home_pos.y - w.height * 0.45,
                        w.width,
                        w.height * 0.9,
                        Color::new(0.08, 0.08, 0.11, 0.35),
                    );
                }
            }
        }

        // 6. Shockwaves & Particles
        for sw in &self.shockwaves {
            let alpha = (1.0 - sw.life / sw.max_life).powi(2) * 0.78;
            let (r, g, b) = sw.color;
            draw_circle_lines(
                sw.pos.x,
                sw.pos.y,
                sw.radius,
                1.8,
                Color::new(r, g, b, alpha),
            );
        }

        for p in &self.particles {
            let alpha = (1.0 - p.life / p.max_life).powf(1.4);
            let (r, g, b) = p.color;
            draw_circle(p.pos.x, p.pos.y, p.size * alpha, Color::new(r, g, b, alpha));
        }

        // 7. Plucked & Tethered Floating Word Chips
        for w in &self.words {
            if matches!(w.state, WordState::InPage) {
                continue;
            }

            if view.is_some_and(|v| !v.around(w.pos, (w.width + w.height) * 0.76 + 39.0)) {
                continue;
            }

            match w.state {
                WordState::Tethered { .. } => {
                    let (cr, cg, cb) = w.chip_rgb;
                    draw_tilted_word_chip(
                        w.pos,
                        w.width + 14.0,
                        w.height + 10.0,
                        w.angle,
                        &w.text,
                        w.font_size,
                        Color::new(cr * 0.25, cg * 0.25, cb * 0.25, 0.82),
                        Color::new(cr, cg, cb, 0.98),
                        Color::new(1.0, 1.0, 1.0, 1.0),
                        1.7,
                    );
                }
                WordState::Plucked {
                    timer,
                    max_life,
                    filled_highlight,
                } => {
                    let (cr, cg, cb) = w.chip_rgb;
                    let fade = (1.0 - (timer / max_life).powi(3)).clamp(0.25, 1.0);
                    let (fill_col, border_col, text_col) = if filled_highlight {
                        (
                            Color::new(cr, cg, cb, 0.94 * fade),
                            Color::new(1.0, 1.0, 1.0, 0.95 * fade),
                            Color::new(0.02, 0.02, 0.04, 0.98 * fade),
                        )
                    } else {
                        (
                            Color::new(0.02, 0.02, 0.04, 0.92 * fade),
                            Color::new(cr, cg, cb, 0.90 * fade),
                            Color::new(
                                cr * 0.45 + 0.55,
                                cg * 0.45 + 0.55,
                                cb * 0.45 + 0.55,
                                0.98 * fade,
                            ),
                        )
                    };
                    draw_tilted_word_chip(
                        w.pos,
                        w.width + 12.0,
                        w.height + 8.0,
                        w.angle,
                        &w.text,
                        w.font_size,
                        fill_col,
                        border_col,
                        text_col,
                        1.4,
                    );
                }
                _ => {}
            }
        }
    }

    fn draw_article_links_panel(&mut self, primary_rgb: (f32, f32, f32)) {
        let ibx = self.infobox.pos.x;
        let iby = self.infobox.pos.y;
        let ibw = self.infobox.width;
        let ibh = self.infobox.height;

        draw_rectangle(ibx, iby, ibw, ibh, Color::new(0.01, 0.01, 0.015, 0.96));
        draw_line(
            ibx,
            iby,
            ibx,
            iby + ibh,
            1.2,
            Color::new(0.22, 0.22, 0.26, 0.90),
        );
        draw_line(
            ibx + ibw,
            iby,
            ibx + ibw,
            iby + ibh,
            1.2,
            Color::new(0.22, 0.22, 0.26, 0.90),
        );
        draw_line(
            ibx,
            iby,
            ibx + ibw,
            iby,
            1.2,
            Color::new(0.22, 0.22, 0.26, 0.90),
        );
        draw_line(
            ibx,
            iby + ibh,
            ibx + ibw,
            iby + ibh,
            1.2,
            Color::new(0.22, 0.22, 0.26, 0.90),
        );

        // This is an invented NOEMA phenotype, not a scientific diagram from Wikipedia.
        let diag_cx = ibx + ibw * 0.5;
        let diag_cy = iby + 62.0;
        let wire_col = Color::new(0.55, 0.58, 0.65, 0.78);
        let accent_col = Color::new(primary_rgb.0, primary_rgb.1, primary_rgb.2, 0.85);
        draw_rectangle_lines(diag_cx - 18.0, diag_cy - 28.0, 36.0, 26.0, 1.2, wire_col);
        draw_rectangle_lines(diag_cx - 12.0, diag_cy - 22.0, 24.0, 14.0, 1.0, accent_col);
        draw_rectangle_lines(diag_cx - 22.0, diag_cy + 2.0, 44.0, 38.0, 1.4, wire_col);
        draw_rectangle_lines(diag_cx - 14.0, diag_cy + 10.0, 28.0, 22.0, 1.1, wire_col);
        for i in 0..4 {
            let y_off = -18.0 + i as f32 * 11.0;
            let spread = 16.0 + (i as f32 - 1.5).abs() * 8.0;
            let wave = (self.ui_phase + i as f32 * 0.8).sin() * 3.0;
            for &side in &[-1.0_f32, 1.0_f32] {
                let hip = Vec2::new(diag_cx + side * 18.0, diag_cy + y_off);
                let knee = Vec2::new(
                    diag_cx + side * (44.0 + spread),
                    diag_cy + y_off - 12.0 + wave,
                );
                let tip = Vec2::new(
                    diag_cx + side * (74.0 + spread),
                    diag_cy + y_off + 10.0 - wave,
                );
                draw_line(hip.x, hip.y, knee.x, knee.y, 1.1, wire_col);
                draw_line(knee.x, knee.y, tip.x, tip.y, 1.0, wire_col);
                draw_circle(knee.x, knee.y, 2.0, accent_col);
            }
        }

        let safe_title = truncate_str(&self.infobox.title, 28);
        let title_w = safe_title.chars().count() as f32 * 16.5 * 0.48;
        draw_text(
            &safe_title,
            ibx + ((ibw - title_w) * 0.5).max(14.0),
            iby + 142.0,
            16.5,
            Color::new(0.84, 0.85, 0.90, 0.95),
        );
        let source_header = "ARTICLE LINKS // WIKIPEDIA";
        let header_w = source_header.len() as f32 * 15.0 * 0.48;
        draw_text(
            source_header,
            ibx + (ibw - header_w) * 0.5,
            iby + 177.0,
            15.0,
            accent_col,
        );
        draw_text(
            &self.source_label,
            ibx + 18.0,
            iby + 202.0,
            12.5,
            Color::new(0.66, 0.70, 0.82, 0.92),
        );
        draw_text(
            format!(
                "{} source links returned",
                self.infobox.related_topics.len()
            ),
            ibx + 18.0,
            iby + 226.0,
            13.0,
            Color::new(0.76, 0.79, 0.88, 0.9),
        );

        let mut y = iby + 256.0;
        for topic in self.infobox.related_topics.iter().take(13) {
            let label = truncate_str(topic, 30);
            draw_circle(ibx + 22.0, y - 5.0, 2.4, accent_col);
            draw_text(
                &label,
                ibx + 34.0,
                y,
                15.0,
                Color::new(0.62, 0.72, 0.98, 0.96),
            );
            self.infobox.clickables.push(InfoboxClickable {
                rect_min: Vec2::new(ibx + 30.0, y - 16.0),
                rect_max: Vec2::new(ibx + ibw - 12.0, y + 5.0),
                target_topic: topic.clone(),
            });
            y += 25.0;
        }
        if self.infobox.related_topics.is_empty() {
            draw_text(
                "Waiting for source links…",
                ibx + 18.0,
                y,
                14.0,
                Color::new(0.68, 0.70, 0.78, 0.78),
            );
        }
        draw_text(
            "O opens the original article",
            ibx + 18.0,
            iby + ibh - 20.0,
            12.0,
            Color::new(0.58, 0.63, 0.76, 0.86),
        );
    }

    fn draw_article_link_map(&mut self, primary_rgb: (f32, f32, f32)) {
        let cx = self.knowledge_links_pos.x;
        let cy = self.knowledge_links_pos.y;
        let w = 620.0;
        let h = 76.0;
        draw_rectangle(cx, cy, w, h, Color::new(0.01, 0.01, 0.015, 0.95));
        draw_rectangle_lines(cx, cy, w, h, 1.0, Color::new(0.16, 0.16, 0.20, 0.80));
        draw_text(
            "ARTICLE LINKS // WIKIPEDIA SOURCE LINKS, NOT A TAXONOMY",
            cx + 14.0,
            cy + 17.0,
            12.5,
            Color::new(0.70, 0.74, 0.85, 0.9),
        );
        let links: Vec<String> = self
            .infobox
            .related_topics
            .iter()
            .take(3)
            .cloned()
            .collect();
        if links.is_empty() {
            draw_text(
                "Source links appear when an article is available.",
                cx + 14.0,
                cy + 52.0,
                15.0,
                Color::new(0.68, 0.70, 0.78, 0.84),
            );
            return;
        }

        let node_y = cy + 54.0;
        let node_xs = [cx + 26.0, cx + 222.0, cx + 420.0];
        for (index, topic) in links.into_iter().enumerate() {
            let node_x = node_xs[index];
            if index == 0 {
                draw_circle(
                    cx + 8.0,
                    node_y - 5.0,
                    3.0,
                    Color::new(primary_rgb.0, primary_rgb.1, primary_rgb.2, 0.92),
                );
            }
            draw_line(
                cx + 12.0,
                node_y - 5.0,
                node_x,
                node_y - 5.0,
                1.0,
                Color::new(0.45, 0.48, 0.58, 0.7),
            );
            draw_circle(
                node_x,
                node_y - 5.0,
                3.2,
                Color::new(primary_rgb.0, primary_rgb.1, primary_rgb.2, 0.92),
            );
            let label = truncate_str(&topic, 23);
            draw_text(
                &label,
                node_x + 8.0,
                node_y,
                14.5,
                Color::new(0.62, 0.72, 0.98, 0.96),
            );
            self.infobox.clickables.push(InfoboxClickable {
                rect_min: Vec2::new(node_x + 4.0, node_y - 17.0),
                rect_max: Vec2::new((node_x + 190.0).min(cx + w - 8.0), node_y + 5.0),
                target_topic: topic,
            });
        }
    }
}

fn truncate_str(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

#[allow(clippy::too_many_arguments)] // The primitive exposes independent geometry and palette controls.
fn draw_tilted_word_chip(
    center: Vec2,
    width: f32,
    height: f32,
    angle: f32,
    text: &str,
    font_size: f32,
    fill: Color,
    border: Color,
    text_color: Color,
    border_thickness: f32,
) {
    let c = angle.cos();
    let s = angle.sin();
    let right = Vec2::new(c, s) * (width * 0.5);
    let down = Vec2::new(-s, c) * (height * 0.5);
    let p0 = center - right - down;
    let p1 = center + right - down;
    let p2 = center + right + down;
    let p3 = center - right + down;
    draw_triangle(p0, p1, p2, fill);
    draw_triangle(p0, p2, p3, fill);
    draw_line(p0.x, p0.y, p1.x, p1.y, border_thickness, border);
    draw_line(p1.x, p1.y, p2.x, p2.y, border_thickness, border);
    draw_line(p2.x, p2.y, p3.x, p3.y, border_thickness, border);
    draw_line(p3.x, p3.y, p0.x, p0.y, border_thickness, border);
    draw_text(
        text,
        center.x - width * 0.42,
        center.y + font_size * 0.32,
        font_size,
        text_color,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_values_escape_reserved_and_unicode_characters() {
        assert_eq!(
            encode_query_component("C & C/蜂#1 + 50%"),
            "C%20%26%20C%2F%E8%9C%82%231%20%2B%2050%25"
        );
    }

    #[test]
    fn wikipedia_title_url_uses_safe_article_title_encoding() {
        let url = title_api_url("C & C/蜂#1");
        assert!(url.ends_with("titles=C_%26_C%2F%E8%9C%82%231"));
        assert!(!url.contains("#1"));
        assert!(!url.contains("&_C/"));
    }

    #[test]
    fn parsed_article_keeps_only_returned_non_namespace_links() {
        let fixture = r#"{
            "query": {"pages": [{
                "title": "Velvet worm",
                "extract": "Onychophora are a group of soft-bodied, many-legged animals with a rich evolutionary history and distinctive sensory features.",
                "links": [
                    {"title": "Ecdysozoa"},
                    {"title": "Category:Animals"},
                    {"title": "Lobopodia"},
                    {"title": null}
                ]
            }]}
        }"#;
        let response: MediaWikiResponse = serde_json::from_str(fixture).unwrap();
        let page = page_from_title_response(response, "Fallback").unwrap();
        assert_eq!(page.title, "Velvet worm");
        assert!(page.extract.starts_with("Onychophora"));
        assert_eq!(page.linked_titles, ["Ecdysozoa", "Lobopodia"]);
    }

    #[test]
    fn missing_or_too_short_pages_do_not_look_like_articles() {
        let fixture = r#"{"query":{"pages":[{"title":"Nothing","extract":""}]}}"#;
        let response: MediaWikiResponse = serde_json::from_str(fixture).unwrap();
        assert!(page_from_title_response(response, "Nothing").is_none());
    }
}
