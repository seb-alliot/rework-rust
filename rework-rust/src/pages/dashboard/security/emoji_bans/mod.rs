//! `/dashboard/{guild_id}/security/filters/emojis`: the emojis, stickers and
//! servers of origin forbidden, one sanction each (`/emoji-bans`), as
//! `EmojiBansPanel.svelte`. The servers are searched with `?q=`, the emojis of
//! one of them opened with `?source=`.
mod texts;

use std::collections::HashSet;

use runique::prelude::{serde_json::json, *};
use runique::{axum::extract::rejection::QueryRejection, http::request::Request as Page};

use super::answers::{check_action, done};
use super::filter_tabs::{FILTERS, filter_page, filter_tabs};
use crate::common::{format::is_discord_id, response::Failure};
use crate::formulaires::automod::{EmojiBan, Picked};
use crate::guild::access::Own;
use crate::guild::automod::emoji_bans;
use crate::pages::dashboard::shared::route_answers::{path_with, read_answer};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        htmx_forms::{is_from_htmx, refused, saved, why_refused},
        measures::PageTab,
        member_visit::{OwnVisit, Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/security/emoji_bans.html";
/// All of the page under its tabs, which htmx replaces.
const FRAGMENT: &str = "pages/dashboard/security/_emoji_bans.html";
/// What the templates call the form that adds a rule.
const NEW_RULE: &str = "new_rule";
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
/// How long the sanction of a new rule lasts, unless it is changed.
const USUAL_MINUTES: &str = "60";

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
    /// This page with its search, where its forms are sent.
    here: String,
    /// The same without its search: where a rule is taken out.
    rules: String,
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
    /// What adds it: `EmojiBan::PICKED`.
    picked: String,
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
    picked: String,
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
    /// What a change sends besides the sanction: `EmojiBan::PICKED`.
    picked: String,
}

fn picked(kind: &str, key: &str, name: Option<&str>, icon_url: Option<&str>) -> String {
    let picked = Picked {
        kind: kind.to_string(),
        key: key.to_string(),
        name: name.map(str::to_string),
        icon_url: icon_url.map(str::to_string),
    };
    json!(picked).to_string()
}

impl Asked {
    /// What is searched, and the server whose emojis are opened.
    fn read(self) -> (String, Option<String>) {
        let query = self.q.trim().chars().take(100).collect();
        (
            query,
            Some(self.source).filter(|source| is_discord_id(source)),
        )
    }
}

/// The address of the page with this search.
fn address(guild_id: &str, query: &str, source: Option<&str>) -> String {
    let mut here = filter_page(guild_id, TAB);
    if !query.is_empty() {
        here.push_str(&format!("?q={}", urlencoding::encode(query)));
        if let Some(source) = source {
            here.push_str(&format!("&source={source}"));
        }
    }
    here
}

pub async fn emoji_bans(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, asked, None).await
}

/// Adds what was written or picked, or changes the sanction of a rule.
pub async fn add_rule(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    emoji_bans::check_write(&engine.db, &visit.member).await?;
    let Query(asked) = asked.unwrap_or_default();
    let (query, source) = asked.read();
    let here = address(visit.guild_id(), &query, source.as_deref());
    let asked = Asked {
        q: query,
        source: source.unwrap_or_default(),
    };
    let sent =
        match ValidationForm::try_form(request.form::<EmojiBan>(EmojiBan::NAME), &request).await {
            Ok(form) => form.into_form(),
            Err(form) => {
                let is_written = form.form.fields()[EmojiBan::PICKED].value().is_empty();
                if is_written {
                    return show(&engine, &visit, request, asked, Some(form)).await;
                }
                return Ok(refused(&request, why_refused(&form.form), &here).await);
            }
        };
    if let Err(why) = sent.write(&engine, &visit.member).await {
        return Ok(refused(&request, why, &here).await);
    }
    if is_from_htmx(&request.headers) {
        return Ok(saved(show(&engine, &visit, request, asked, None).await?));
    }
    Ok(done(&request, Some("eb_saved"), &here).await)
}

/// Lets members use an emoji, a sticker or those of a server again.
pub async fn remove_rule(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let here = filter_page(visit.guild_id(), TAB);
    let rule = path_with("id", request.get_path("rule_id").unwrap_or_default())?;
    let removed = match check_action(&request).await {
        Ok(()) => emoji_bans::remove(visit.engine(), Own(visit.member.clone()), rule).await,
        Err(why) => Err(why),
    };
    if let Err(why) = removed {
        return Ok(refused(&request, why, &here).await);
    }
    if is_from_htmx(&request.headers) {
        return show(&engine, &visit, request, asked, None).await;
    }
    Ok(done(&request, None, &here).await)
}

/// The form that adds a rule, as it opens.
fn new_rule(request: &Page) -> EmojiBan {
    let mut form: EmojiBan = request.form(EmojiBan::NAME);
    form.clear();
    form.add_value("duration_min", USUAL_MINUTES);
    form
}

/// The page, or what is under its tabs for htmx; `sent` is a form refused.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    asked: Asked,
    sent: Option<EmojiBan>,
) -> Result<Response, Failure> {
    let (query, source) = asked.read();
    let search_path = format!("/emoji-bans/search?q={}", urlencoding::encode(&query));
    let source_path = source
        .as_ref()
        .map(|source| format!("/emoji-bans/sources/{source}"));
    let (shell, answer, servers, assets) = tokio::join!(
        page_frame::load(engine, &visit.member, FILTERS),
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
                            picked: picked("EMOJI", &emoji.id, Some(&emoji.name), Some(&emoji.url)),
                            url: emoji.url,
                        }));
                        shown.extend(opened.stickers.into_iter().map(|sticker| ShownAsset {
                            banned: is_banned("STICKER", &sticker.id),
                            picked: picked(
                                "STICKER",
                                &sticker.id,
                                Some(&sticker.name),
                                Some(&sticker.url),
                            ),
                            title: sticker.name,
                            url: sticker.url,
                        }));
                    }
                    ShownServer {
                        banned: is_banned("SOURCE_GUILD", &server.guild_id),
                        picked: picked(
                            "SOURCE_GUILD",
                            &server.guild_id,
                            Some(&server.name),
                            server.icon_url.as_deref(),
                        ),
                        kotbo_present: server.kotbo_present,
                        toggle: address(id, &query, (!is_open).then_some(server.guild_id.as_str())),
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
            actions: actions(),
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
        here: address(id, &query, source.as_deref()),
        rules: filter_page(id, TAB),
        content,
        text: texts(texts::TEXTS),
    };
    let mut form = sent.unwrap_or_else(|| new_rule(&request));
    let choices = ACTIONS.map(|(value, label)| (value.to_string(), text(label)));
    let form_fields = form.forms_mut();
    form_fields.field_choices("action", &text("eb_sanction"), choices.into());
    for name in ["action", "duration_min", "key"] {
        form_fields.field_disabled(name, !may_manage);
    }
    request.context.insert(NEW_RULE, &form);
    let (template, shell) = if is_from_htmx(&request.headers) {
        (FRAGMENT, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "emojis", &page))
}

fn actions() -> Vec<Action> {
    ACTIONS
        .into_iter()
        .map(|(value, label)| Action {
            value,
            label: text(label),
        })
        .collect()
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
        picked: picked(
            &rule.kind,
            &rule.key,
            rule.name.as_deref(),
            rule.icon_url.as_deref(),
        ),
        icon_url: rule.icon_url,
        action: rule.action,
    }
}
