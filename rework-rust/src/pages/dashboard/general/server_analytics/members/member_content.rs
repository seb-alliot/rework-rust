//! What one member posts, in short: the tab « Contenu » of their file, as
//! `MemberContentPanel.svelte`. It has a period of its own.
use runique::prelude::*;

use dashboard_frame::visit::member_visit::Visit;
use guild_analytics::conversation::posted_content;
use server_analytics_frame::drawing::{
    chart_card::{SERIES, SERIES_NEUTRAL, written_number},
    parts::{Bar, Shares, bars, share_of},
};
use tools::{
    answers::route_answers::{query_in, read_long_answer},
    figures::measures::PageTab,
    writing::translated_texts::{percent, text},
};

const PERIODS: [(&str, &str); 3] = [
    ("30", "an_period_30d"),
    ("90", "an_period_90d"),
    ("365", "an_period_365d"),
];
const MOST_EMOJIS: usize = 6;
const MOST_SITES: usize = 5;

#[derive(Default, Deserialize)]
#[serde(default)]
struct Answer {
    totals: HashMap<String, f64>,
    emojis: Vec<Emoji>,
    reactions: Vec<Emoji>,
    domains: Vec<Domain>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Emoji {
    key: String,
    origin: String,
    count: f64,
    name: Option<String>,
    image_url: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Domain {
    domain: String,
    count: f64,
}

#[derive(Serialize)]
pub struct MemberContent {
    periods: Vec<PageTab>,
    /// The statistics can't be read.
    has_failed: bool,
    is_empty: bool,
    facts: Vec<Fact>,
    kinds: Option<Shares>,
    emojis: Vec<Bar>,
    reactions: Vec<Bar>,
    sites: Vec<Bar>,
}

#[derive(Serialize)]
struct Fact {
    label: String,
    value: String,
}

impl MemberContent {
    /// `here`: the address of the tab.
    pub async fn ask(visit: &Visit, user_id: &str, period: Option<&str>, here: &str) -> Self {
        let period = PERIODS
            .iter()
            .map(|(days, _)| *days)
            .find(|days| period == Some(*days))
            .unwrap_or(PERIODS[0].0);
        let asked = format!("/analytics/content?period={period}&userId={user_id}");
        let answer = read_long_answer::<Answer>(async {
            posted_content::read(visit.engine(), visit.member.clone(), query_in(&asked)?).await
        })
        .await;
        let has_failed = answer.is_none();
        let answer = answer.unwrap_or_default();
        let read = |key: &str| answer.totals.get(key).copied().unwrap_or_default();
        let messages = read("messages");
        let share = |label: &str, key: &str| Fact {
            label: text(label),
            value: percent(share_of(read(key), messages), 0),
        };
        Self {
            periods: PERIODS
                .iter()
                .map(|(days, label)| PageTab {
                    label: text(label),
                    icon: "",
                    href: format!("{here}?period={days}"),
                    active: *days == period,
                })
                .collect(),
            has_failed,
            is_empty: messages == 0.0,
            facts: vec![
                Fact {
                    label: text("anx_kpi_messages"),
                    value: written_number(messages),
                },
                share("anx_content_kpi_emoji", "withEmoji"),
                share("anx_type_gif", "typeGif"),
                share("anx_content_kpi_markdown", "withMarkdown"),
                share("anx_content_kpi_link", "withLink"),
            ],
            kinds: (messages > 0.0).then(|| {
                Shares::of(vec![
                    (text("anx_type_text"), SERIES_NEUTRAL, read("typeText")),
                    (text("anx_type_image"), SERIES[0], read("typeImage")),
                    (text("anx_type_gif"), SERIES[1], read("typeGif")),
                    (text("anx_type_link"), SERIES[2], read("typeLink")),
                    (text("anx_type_video"), SERIES[3], read("typeVideo")),
                    (text("anx_type_sticker"), SERIES[4], read("typeSticker")),
                    (text("anx_type_forward"), SERIES[5], read("typeForward")),
                    (
                        text("anx_type_voice"),
                        SERIES[6],
                        read("typeVoice") + read("typeAudio"),
                    ),
                    (
                        text("anx_type_other"),
                        SERIES[7],
                        read("typeFile") + read("typePoll"),
                    ),
                ])
            }),
            emojis: emoji_bars(&answer.emojis, SERIES[0]),
            reactions: emoji_bars(&answer.reactions, SERIES[1]),
            sites: site_bars(&answer.domains),
        }
    }
}

fn emoji_bars(emojis: &[Emoji], color: &'static str) -> Vec<Bar> {
    let shown = &emojis[..emojis.len().min(MOST_EMOJIS)];
    let counts: Vec<f64> = shown.iter().map(|emoji| emoji.count).collect();
    let items = shown
        .iter()
        .map(|emoji| {
            let is_unicode = emoji.origin == "unicode";
            Bar {
                label: if is_unicode {
                    emoji.key.clone()
                } else {
                    format!(":{}:", emoji.name.as_deref().unwrap_or("?"))
                },
                value_label: written_number(emoji.count),
                color: Some(color),
                image: emoji.image_url.clone(),
                // Without an image, a server's emoji has its id as key.
                glyph: Some(if is_unicode {
                    emoji.key.clone()
                } else {
                    ":".to_string()
                }),
                ..Bar::default()
            }
        })
        .collect();
    bars(items, &counts, None)
}

fn site_bars(sites: &[Domain]) -> Vec<Bar> {
    let shown = &sites[..sites.len().min(MOST_SITES)];
    let counts: Vec<f64> = shown.iter().map(|site| site.count).collect();
    let items = shown
        .iter()
        .map(|site| Bar {
            label: site.domain.clone(),
            value_label: written_number(site.count),
            color: Some(SERIES[2]),
            ..Bar::default()
        })
        .collect();
    bars(items, &counts, None)
}
