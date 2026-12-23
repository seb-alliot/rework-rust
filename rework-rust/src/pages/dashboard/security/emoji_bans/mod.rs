//! `/dashboard/{guild_id}/security/filters/emojis`: the emojis, stickers and
//! servers of origin forbidden, one sanction each (`/emoji-bans`), as
//! `EmojiBansPanel.svelte`. The servers are searched with `?q=`, the emojis of
//! one of them opened with `?source=`.
mod texts;

use std::collections::HashSet;

use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::filter_tabs::{FILTERS, filter_page, filter_tabs};
use crate::common::{format::is_discord_id, response::Failure};
use crate::guild::access::Own;
use crate::guild::automod::emoji_bans;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        measures::PageTab,
        member_visit::Visit,
        page_links::link_to,
        translated_texts::{Texts, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/security/emoji_bans.html";
const TAB: &str = "emojis";
const MODULE: &str = "automod";

/// The sanctions, with their label.
const ACTIONS: [(&str, &str); 7] = [
    ("DELETE", "eb_action_delete"),
    ("WARN", "eb_action_warn"),
    ("TIMEOUT", "eb_action_timeout"),
    ("JAIL", "eb_action_jail"),
    ("KICK", "eb_action_kick"),
    ("SOFTBAN", "eb_action_softban"),
    ("BAN", "eb_action_ban"),
];
/// Those that last a while.
pub const WITH_DURATION: &str = "TIMEOUT BAN JAIL";

#[derive(Deserialize, Default)]
pub struct Asked {
    #[serde(default)]
    q: String,
    #[serde(default)]
    source: String,
}

/// `/emoji-bans`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    #[serde(default)]
    rules: Vec<Rule>,
    #[serde(default)]
    max_rules: u32,
    #[serde(default)]
    jail_configured: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Rule {
    id: String,
    kind: String,
    key: String,
    name: Option<String>,
    icon_url: Option<String>,
    action: String,
    duration_min: Option<i64>,
}

#[derive(Deserialize)]
struct Servers {
    #[serde(default)]
    servers: Vec<Server>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Server {
    guild_id: String,
    name: String,
    icon_url: Option<String>,
    #[serde(default)]
    kotbo_present: bool,
}

/// `/emoji-bans/sources/{id}`.
#[derive(Deserialize)]
struct Assets {
    #[serde(default)]
    emojis: Vec<Asset>,
    #[serde(default)]
    stickers: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    id: String,
    name: String,
    url: String,
}

/// What `pages/dashboard/security/emoji_bans.html` shows.
#[derive(Serialize)]
struct EmojiBansPage {
    is_off: bool,
    modules: String,
    tabs: Vec<PageTab>,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    may_manage: bool,
    actions: Vec<Action>,
    jail_configured: bool,
    query: String,
    /// `None` before a search.
    servers: Option<Vec<ShownServer>>,
    rules_title: String,
    rules: Vec<ShownRule>,
}

#[derive(Serialize)]
struct Action {
    value: &'static str,
    label: String,
}

#[derive(Serialize)]
struct ShownServer {
    name: String,
    icon_url: Option<String>,
    /// What adds it, sent as it is.
    body: String,
    banned: bool,
    kotbo_present: bool,
    /// The address that opens its emojis, or closes them.
    toggle: String,
    is_open: bool,
    /// Its emojis then its stickers, when opened.
    assets: Vec<ShownAsset>,
}

#[derive(Serialize)]
struct ShownAsset {
    title: String,
    url: String,
    body: String,
    banned: bool,
}

#[derive(Serialize)]
struct ShownRule {
    id: String,
    kind: &'static str,
    /// The emoji itself, for those written as text.
    unicode: String,
    icon_url: Option<String>,
    icon: &'static str,
    name: String,
    kind_label: String,
    action: String,
    /// What the field of the duration holds: the saved one, or 60 for a
    /// sanction that doesn't last yet.
    duration: String,
    has_duration: bool,
    /// What a change sends besides the sanction.
    body: String,
}

fn draft(kind: &str, key: &str, name: Option<&str>, icon_url: Option<&str>) -> String {
    json!({ "kind": kind, "key": key, "name": name, "iconUrl": icon_url }).to_string()
}

pub async fn emoji_bans(
    Extension(engine): Extension<AEngine>,
    Query(asked): Query<Asked>,
    visit: Visit,
) -> Result<Response, Failure> {
    let query = asked.q.trim().chars().take(100).collect::<String>();
    let source = Some(asked.source).filter(|source| is_discord_id(source));
    let search_path = format!("/emoji-bans/search?q={}", urlencoding::encode(&query));
    let source_path = source
        .as_ref()
        .map(|source| format!("/emoji-bans/sources/{source}"));
    let (shell, answer, servers, assets) = tokio::join!(
        page_frame::load(&engine, &visit.member, FILTERS),
        read_answer::<Answer>(emoji_bans::read(visit.engine(), Own(visit.member.clone()))),
        async {
            if query.is_empty() {
                None
            } else {
                visit.ask_bot::<Servers>(&search_path).await
            }
        },
        async {
            match &source_path {
                Some(path) => visit.ask_bot::<Assets>(path).await,
                None => None,
            }
        },
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let here = filter_page(id, TAB);
    let content = answer.map(|answer| {
        let banned: HashSet<(String, String)> = answer
            .rules
            .iter()
            .map(|rule| (rule.kind.clone(), rule.key.clone()))
            .collect();
        let is_banned =
            |kind: &str, key: &str| banned.contains(&(kind.to_string(), key.to_string()));
        let mut assets = assets;
        let servers = (!query.is_empty()).then(|| {
            servers
                .map(|answer| answer.servers)
                .unwrap_or_default()
                .into_iter()
                .map(|server| {
                    let is_open = source.as_deref() == Some(server.guild_id.as_str());
                    let opened = if is_open { assets.take() } else { None };
                    let mut shown = Vec::new();
                    if let Some(opened) = opened {
                        shown.extend(opened.emojis.into_iter().map(|emoji| ShownAsset {
                            title: format!(":{}:", emoji.name),
                            banned: is_banned("EMOJI", &emoji.id),
                            body: draft("EMOJI", &emoji.id, Some(&emoji.name), Some(&emoji.url)),
                            url: emoji.url,
                        }));
                        shown.extend(opened.stickers.into_iter().map(|sticker| ShownAsset {
                            banned: is_banned("STICKER", &sticker.id),
                            body: draft(
                                "STICKER",
                                &sticker.id,
                                Some(&sticker.name),
                                Some(&sticker.url),
                            ),
                            title: sticker.name,
                            url: sticker.url,
                        }));
                    }
                    let searched = format!("{here}?q={}", urlencoding::encode(&query));
                    ShownServer {
                        banned: is_banned("SOURCE_GUILD", &server.guild_id),
                        body: draft(
                            "SOURCE_GUILD",
                            &server.guild_id,
                            Some(&server.name),
                            server.icon_url.as_deref(),
                        ),
                        kotbo_present: server.kotbo_present,
                        toggle: if is_open {
                            searched
                        } else {
                            format!("{searched}&source={}", server.guild_id)
                        },
                        is_open,
                        assets: shown,
                        name: server.name,
                        icon_url: server.icon_url,
                    }
                })
                .collect()
        });
        let rules_title = text_with(
            "eb_rules_title",
            &[
                ("count", &answer.rules.len().to_string()),
                ("max", &answer.max_rules.to_string()),
            ],
        );
        let rules = answer.rules.into_iter().map(shown_rule).collect();
        Content {
            may_manage,
            actions: ACTIONS
                .into_iter()
                .map(|(value, label)| Action {
                    value,
                    label: text(label),
                })
                .collect(),
            jail_configured: answer.jail_configured,
            query: query.clone(),
            servers,
            rules_title,
            rules,
        }
    });
    let page = EmojiBansPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        tabs: filter_tabs(id, TAB),
        content,
        text: texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "emojis", &page).await)
}

fn shown_rule(rule: Rule) -> ShownRule {
    let (kind, kind_label) = match rule.kind.as_str() {
        "EMOJI" => ("EMOJI", "eb_kind_emoji"),
        "UNICODE" => ("UNICODE", "eb_kind_unicode"),
        "STICKER" => ("STICKER", "eb_kind_sticker"),
        _ => ("SOURCE_GUILD", "eb_kind_server"),
    };
    let named = rule.name.clone().unwrap_or_else(|| rule.key.clone());
    let has_duration = WITH_DURATION.split(' ').any(|action| action == rule.action);
    ShownRule {
        id: rule.id,
        kind,
        unicode: if kind == "UNICODE" {
            rule.key.clone()
        } else {
            String::new()
        },
        icon: if kind == "SOURCE_GUILD" {
            "globe"
        } else {
            "smile"
        },
        name: if kind == "EMOJI" {
            format!(":{named}:")
        } else {
            named
        },
        kind_label: text(kind_label),
        duration: match (has_duration, rule.duration_min) {
            (_, Some(minutes)) => minutes.to_string(),
            (true, None) => String::new(),
            (false, None) => "60".to_string(),
        },
        has_duration,
        body: draft(
            &rule.kind,
            &rule.key,
            rule.name.as_deref(),
            rule.icon_url.as_deref(),
        ),
        icon_url: rule.icon_url,
        action: rule.action,
    }
}
