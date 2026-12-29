//! What the server is, and what comes from it here.
use runique::prelude::*;

use super::{
    ASSETS, MEMBERS, Opened, Wearer,
    answer::{Asset, Profile},
    day_bars, discord_image, emoji_name, sticker_name,
};
use server_analytics_frame::drawing::{
    chart_card::written_number,
    parts::{Bar, bars},
    sheet_parts::Fact,
};
use tools::{
    figures::{charts::Chart, measures::Figure},
    writing::{
        local_dates::{LocalDate, Written},
        translated_texts::{number, text, text_with},
    },
};

const TOP_ASSETS: usize = 5;
const FIRST_WEARERS: usize = 5;

#[derive(Serialize)]
pub struct OverviewTab {
    figures: Vec<Figure>,
    usage: Option<Chart>,
    assets: Vec<Bar>,
    /// To see them all.
    assets_href: Option<String>,
    wearers: Vec<Wearer>,
    wearers_href: Option<String>,
    description: String,
    about: Option<About>,
}

#[derive(Serialize)]
struct About {
    invite: Option<Invite>,
    discovery: Option<String>,
    site: Option<String>,
    facts: Vec<Fact>,
    /// What Discord calls the features of a server: they aren't translated.
    features: Vec<String>,
}

#[derive(Serialize)]
struct Invite {
    kind: String,
    url: String,
    /// The sheet of the link, for this server's.
    numbers: Option<String>,
}

impl OverviewTab {
    pub fn of(opened: &Opened<'_>) -> Self {
        let answer = opened.answer;
        let (assets, holders) = (&answer.assets, &answer.tag_holders);
        let activity = answer.activity.as_ref();
        let known = |value: Option<f64>| value.map_or_else(|| "-".to_string(), written_number);
        let share = activity.and_then(|activity| activity.share_of_guild);
        let hinted = |name: &str, key: &str, value: Option<f64>| {
            value
                .map(|value| text_with(name, &[(key, &written_number(value))]))
                .unwrap_or_default()
        };
        let top = top_assets(&assets.emojis, &assets.stickers);
        Self {
            figures: vec![
                Figure::new("svd_kpi_holders", number(holders.count)).hint(hinted(
                    "svd_kpi_holders_hint",
                    "share",
                    share,
                )),
                Figure::new(
                    "svd_kpi_active7d",
                    known(activity.map(|activity| activity.active7d)),
                ),
                Figure::new(
                    "svd_kpi_messages",
                    known(activity.map(|activity| activity.messages)),
                )
                .hint(hinted(
                    "svd_kpi_messages_hint",
                    "hours",
                    activity.map(|activity| activity.voice_hours),
                )),
                Figure::new("svd_kpi_uses", written_number(assets.total_uses)).hint(text_with(
                    "svd_kpi_uses_hint",
                    &[
                        ("emojis", &assets.emojis.len().to_string()),
                        ("stickers", &assets.stickers.len().to_string()),
                    ],
                )),
            ],
            usage: (assets.total_uses > 0.0 && assets.usage_by_day.len() > 1).then(|| {
                let days = assets.usage_by_day.iter();
                day_bars(
                    "svd_usage_series",
                    days.map(|day| (day.date.clone(), day.count)),
                )
            }),
            assets_href: (!top.is_empty()).then(|| opened.at(ASSETS)),
            assets: top,
            wearers: holders
                .members
                .iter()
                .take(FIRST_WEARERS)
                .map(|holder| Wearer {
                    since: None,
                    ..Wearer::of(opened, holder)
                })
                .collect(),
            wearers_href: (holders.members.len() > FIRST_WEARERS).then(|| opened.at(MEMBERS)),
            description: answer.server.description.clone().unwrap_or_default(),
            about: answer
                .profile
                .as_ref()
                .map(|profile| About::of(opened, profile)),
        }
    }
}

/// The emojis and the stickers the most used, together.
fn top_assets(emojis: &[Asset], stickers: &[Asset]) -> Vec<Bar> {
    let named = |assets: &[Asset], name: fn(&Asset) -> String| {
        assets
            .iter()
            .filter(|asset| asset.uses > 0.0)
            .map(|asset| {
                let bar = Bar {
                    label: name(asset),
                    value_label: written_number(asset.uses),
                    image: discord_image(Some(&asset.image_url)),
                    ..Bar::default()
                };
                (bar, asset.uses)
            })
            .collect::<Vec<_>>()
    };
    let mut used = named(emojis, emoji_name);
    used.extend(named(stickers, sticker_name));
    used.sort_by(|(_, a), (_, b)| b.total_cmp(a));
    used.truncate(TOP_ASSETS);
    let (items, uses): (Vec<Bar>, Vec<f64>) = used.into_iter().unzip();
    bars(items, &uses, None)
}

impl About {
    fn of(opened: &Opened<'_>, profile: &Profile) -> Self {
        let mut facts = vec![Fact::dated(
            "svd_info_created",
            LocalDate::or(
                profile.created_at.as_ref(),
                Written::Day,
                opened.zone,
                "chd_unknown",
            ),
        )];
        if let Some(tier) = profile.premium_tier {
            let count = number(profile.boost_count.unwrap_or_default());
            facts.push(Fact::new(
                "svd_info_boosts",
                text_with(
                    "svd_info_boosts_value",
                    &[("tier", &tier.to_string()), ("count", &count)],
                ),
            ));
        }
        if let Some(locale) = profile.locale.as_ref().filter(|locale| !locale.is_empty()) {
            facts.push(Fact::new("svd_info_locale", locale.clone()));
        }
        if let Some(level) = profile.verification_level {
            let level = level.to_string();
            facts.push(Fact::new(
                "svd_info_verification",
                text_with("svd_info_verification_value", &[("level", &level)]),
            ));
        }
        Self {
            invite: profile.default_invite.as_ref().map(|invite| {
                let code = runique::urlencoding::encode(&invite.code);
                Invite {
                    kind: text(match invite.kind.as_str() {
                        "vanity" => "svd_default_invite_vanity",
                        "widget" => "svd_default_invite_widget",
                        _ => "svd_default_invite_tracked",
                    }),
                    url: invite.url.clone(),
                    numbers: opened
                        .answer
                        .server
                        .is_own_guild
                        .then(|| opened.page(&format!("/invitations?invite={code}"))),
                }
            }),
            discovery: profile.discovery_url.clone(),
            site: profile.site_url.clone(),
            facts,
            features: profile.features.iter().map(|name| readable(name)).collect(),
        }
    }
}

/// `ANIMATED_ICON` as `Animated icon`.
fn readable(feature: &str) -> String {
    let words = feature.to_lowercase().replace('_', " ");
    let mut letters = words.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => words,
    }
}
