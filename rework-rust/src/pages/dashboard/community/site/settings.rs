//! The settings of the site, as `SiteSettings.svelte` and
//! `SiteAutoSettings.svelte`: address, name and tagline, what fills the site by
//! itself, who writes the wiki and the blog without the dashboard, where
//! publications are announced, the rewards, and deleting the site.
use runique::prelude::Serialize;
use runique::prelude::serde_json::Value;

use super::saved::{CatalogAnswer, CatalogChannel, CatalogRole, Site, SiteState};
use crate::pages::dashboard::shared::translated_texts::{number, text, text_with};

/// The days of the weekly summary, Sunday first as the bot counts them.
const WEEKDAYS: [&str; 7] = [
    "ste_auto_day_0",
    "ste_auto_day_1",
    "ste_auto_day_2",
    "ste_auto_day_3",
    "ste_auto_day_4",
    "ste_auto_day_5",
    "ste_auto_day_6",
];

/// What the automatic site starts with, as the bot's `DEFAULT_SITE_AUTO`.
const USUAL_TAG: &str = "annonce";
const USUAL_SHORTEST: i64 = 80;
const USUAL_WEEKDAY: i64 = 1;
const USUAL_HOUR: i64 = 9;
const LONGEST_TAG: usize = 30;
const MOST_CHANNELS: usize = 10;

/// What `components/site/settings.html` shows.
#[derive(Serialize)]
pub struct Settings {
    identity: Identity,
    auto: Auto,
    /// None when neither the wiki nor the blog is on.
    writing: Option<Writing>,
    rewards_are_on: bool,
    deletion: Deletion,
}

#[derive(Serialize)]
struct Identity {
    slug: String,
    base_url: String,
    name: String,
    /// The name of the server, taken when the site has none.
    usual_name: String,
    tagline: String,
    /// The settings as saved: the form sends them back with its switches.
    saved: String,
    shows_pulse: bool,
    redirects_old_links: bool,
    /// `{old}` and `{next}` are filled by the script.
    slug_question: String,
}

/// What fills the site by itself.
#[derive(Serialize)]
struct Auto {
    announcements: bool,
    channels: Vec<Picked>,
    tag: String,
    shortest: i64,
    module_pages: bool,
    /// `{created}` is read in the answer.
    module_pages_made: String,
    weekly: bool,
    weekdays: Vec<Number>,
    hours: Vec<Number>,
}

#[derive(Serialize)]
struct Picked {
    id: String,
    name: String,
    /// Empty for the colour of the text.
    color: String,
    is_picked: bool,
    /// No longer in the server: sent back as it is.
    is_gone: bool,
}

#[derive(Serialize)]
struct Number {
    value: i64,
    label: String,
    is_picked: bool,
}

/// Who writes, and where publications are announced.
#[derive(Serialize)]
struct Writing {
    wiki: Option<Section>,
    blog: Option<Section>,
    opens_comments: bool,
}

/// The wiki or the blog.
#[derive(Serialize)]
struct Section {
    editors: Vec<Picked>,
    channels: Vec<Picked>,
}

#[derive(Serialize)]
struct Deletion {
    slug: String,
    hint: String,
    question: String,
    /// The page of the site, which offers to make one again.
    goes_to: String,
}

/// The settings tab of `site`, with the roles and channels of `catalog`;
/// `page_address` is where deleting the site leads.
pub fn settings(
    state: &SiteState,
    site: &Site,
    catalog: Option<CatalogAnswer>,
    page_address: &str,
) -> Settings {
    let catalog = catalog.unwrap_or_default();
    let section = |is_on: bool, editors: &[String], channel: Option<&String>| {
        is_on.then(|| Section {
            editors: roles(&catalog.roles, editors),
            channels: announce_channels(&catalog.channels, channel),
        })
    };
    let wiki = section(
        state.modules.site_wiki,
        &site.wiki_editor_role_ids,
        site.wiki_announce_channel_id.as_ref(),
    );
    let blog = section(
        state.modules.site_blog,
        &site.blog_editor_role_ids,
        site.blog_announce_channel_id.as_ref(),
    );
    Settings {
        identity: Identity {
            slug: site.slug.clone(),
            base_url: state.base_url.clone(),
            name: site.name.clone().unwrap_or_default(),
            usual_name: state
                .guild
                .as_ref()
                .map(|server| server.name.clone())
                .unwrap_or_default(),
            tagline: site.tagline.clone().unwrap_or_default(),
            saved: if site.settings.0.is_object() {
                site.settings.0.to_string()
            } else {
                "{}".to_string()
            },
            shows_pulse: site.settings.is_not_off("heroPulse"),
            redirects_old_links: site.settings.is_not_off("legacyRedirect"),
            slug_question: format!(
                "{}\n\n{}",
                text("ste_slug_change_title"),
                text_with(
                    "ste_slug_change_confirm",
                    &[("old", "{old}"), ("next", "{next}")]
                )
            ),
        },
        auto: auto(site.settings.auto(), &catalog.channels),
        writing: (wiki.is_some() || blog.is_some()).then(|| Writing {
            wiki,
            blog,
            opens_comments: site.settings.is_not_off("commentsByDefault"),
        }),
        rewards_are_on: site.rewards.get("enabled") != Some(&Value::Bool(false)),
        deletion: deletion(state, site, page_address),
    }
}

/// The roles of the server, those of `picked` checked; one of them the server
/// no longer has is kept.
fn roles(listed: &[CatalogRole], picked: &[String]) -> Vec<Picked> {
    let known = listed.iter().map(|role| Picked {
        id: role.id.clone(),
        name: role.name.clone(),
        color: if role.color == "#000000" {
            String::new()
        } else {
            role.color.clone()
        },
        is_picked: picked.contains(&role.id),
        is_gone: false,
    });
    let gone = picked
        .iter()
        .filter(|id| !listed.iter().any(|role| role.id == **id))
        .map(|id| Picked {
            id: id.clone(),
            name: String::new(),
            color: String::new(),
            is_picked: true,
            is_gone: true,
        });
    known.chain(gone).collect()
}

/// The channels the bot can write in, `picked` selected; kept when the bot can
/// no longer write there.
fn announce_channels(listed: &[CatalogChannel], picked: Option<&String>) -> Vec<Picked> {
    let picked = picked.map(String::as_str).unwrap_or_default();
    let mut channels: Vec<Picked> = listed
        .iter()
        .filter(|channel| channel.bot_can_send)
        .map(|channel| Picked {
            id: channel.id.clone(),
            name: channel.name.clone(),
            color: String::new(),
            is_picked: channel.id == picked,
            is_gone: false,
        })
        .collect();
    if !picked.is_empty() && !channels.iter().any(|channel| channel.is_picked) {
        channels.push(Picked {
            id: picked.to_string(),
            name: String::new(),
            color: String::new(),
            is_picked: true,
            is_gone: true,
        });
    }
    channels
}

/// The automatic site as saved, read as the bot's `normalizeSiteAuto` does.
fn auto(saved: &Value, channels: &[CatalogChannel]) -> Auto {
    let part = |name: &str| saved.get(name).unwrap_or(&Value::Null);
    let (announcements, weekly) = (part("announcements"), part("weeklySummary"));
    let is_on = |part: &Value| part.get("enabled") == Some(&Value::Bool(true));
    let within = |value: Option<&Value>, least: i64, most: i64, usual: i64| {
        let number = value.and_then(|value| match value {
            // An empty text counts as zero, as `Number("")` does for the bot.
            Value::String(written) if written.trim().is_empty() => Some(0.0),
            Value::String(written) => written.trim().parse::<f64>().ok(),
            other => other.as_f64(),
        });
        number
            .filter(|number| number.is_finite())
            .map_or(usual, |number| (number.round() as i64).clamp(least, most))
    };
    let mut picked: Vec<&str> = Vec::new();
    for id in announcements
        .get("channelIds")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
    {
        let is_id = (17..=20).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit());
        if is_id && !picked.contains(&id) && picked.len() < MOST_CHANNELS {
            picked.push(id);
        }
    }
    let tag = announcements
        .get("tag")
        .and_then(Value::as_str)
        .map(tag_of)
        .filter(|tag| !tag.is_empty())
        .unwrap_or_else(|| USUAL_TAG.to_string());
    let weekday = within(weekly.get("weekday"), 0, 6, USUAL_WEEKDAY);
    let hour = within(weekly.get("hour"), 0, 23, USUAL_HOUR);
    let mut listed: Vec<Picked> = channels
        .iter()
        .map(|channel| Picked {
            id: channel.id.clone(),
            name: channel.name.clone(),
            color: String::new(),
            is_picked: picked.contains(&channel.id.as_str()),
            is_gone: false,
        })
        .collect();
    let gone: Vec<Picked> = picked
        .iter()
        .filter(|id| !channels.iter().any(|channel| channel.id == **id))
        .map(|id| Picked {
            id: (*id).to_string(),
            name: String::new(),
            color: String::new(),
            is_picked: true,
            is_gone: true,
        })
        .collect();
    listed.extend(gone);
    Auto {
        announcements: is_on(announcements),
        channels: listed,
        tag,
        shortest: within(announcements.get("minLength"), 0, 2000, USUAL_SHORTEST),
        module_pages: is_on(part("modulePages")),
        module_pages_made: text_with("ste_auto_modules_done", &[("count", "{created}")]),
        weekly: is_on(weekly),
        weekdays: WEEKDAYS
            .iter()
            .zip(0..)
            .map(|(label, value)| Number {
                value,
                label: text(label),
                is_picked: value == weekday,
            })
            .collect(),
        hours: (0..24)
            .map(|value| Number {
                value,
                label: format!("{value:02} h"),
                is_picked: value == hour,
            })
            .collect(),
    }
}

/// A tag as the bot keeps it: lower case, its other characters as dashes.
fn tag_of(written: &str) -> String {
    let mut tag = String::new();
    for character in written.trim().to_lowercase().chars() {
        let is_kept = character.is_ascii_lowercase()
            || character.is_ascii_digit()
            || character == '-'
            || ('à'..='ÿ').contains(&character);
        if is_kept {
            tag.push(character);
        } else if !tag.ends_with('-') {
            tag.push('-');
        }
    }
    tag.trim_matches('-').chars().take(LONGEST_TAG).collect()
}

fn deletion(state: &SiteState, site: &Site, page_address: &str) -> Deletion {
    let published = state
        .pages
        .iter()
        .filter(|page| page.published_at.is_some())
        .count();
    let mut question = vec![
        text("ste_delete_site_title"),
        String::new(),
        text("ste_delete_site_confirm"),
        String::new(),
        format!(
            "• {}",
            text_with(
                "ste_delete_site_impact_pages",
                &[
                    ("n", &number(state.pages.len() as i64)),
                    ("published", &number(published as i64)),
                ],
            )
        ),
    ];
    if site.published {
        let url = format!("{}{}", state.base_url, site.slug);
        question.push(format!(
            "• {}",
            text_with("ste_delete_site_impact_url", &[("url", &url)])
        ));
    }
    Deletion {
        slug: site.slug.clone(),
        hint: text_with("ste_delete_site_type", &[("slug", &site.slug)]),
        question: question.join("\n"),
        goes_to: page_address.to_string(),
    }
}
