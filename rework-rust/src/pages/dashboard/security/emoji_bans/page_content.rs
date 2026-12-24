//! What the page shows of the rules and of the servers to refuse.
use std::collections::HashSet;

use runique::{http::request::Request as Page, prelude::*};

use super::{
    Asked, FRAGMENT, MODULE, NEW_RULE, TAB, TEMPLATE, address,
    bot_answers::{Answer, Assets, Servers},
    rules::{ACTIONS, Action, ShownRule, actions, new_rule, picked_emoji, shown_rule},
    texts::TEXTS,
};
use base::common::web::response::Failure;
use guild_automod::{emoji_bans, formulaires::EmojiBan};
use guild_core::access::Own;
use pages_core::dashboard::{
    layout::page_frame,
    security::filter_tabs::{FILTERS, filter_page, filter_tabs},
    shared::{
        answers::route_answers::read_answer,
        figures::measures::PageTab,
        forms::htmx_forms::is_from_htmx,
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        writing::translated_texts::{Texts, text, text_with, texts},
    },
};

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

/// The page, or what is under its tabs for htmx; `sent` is a form refused.
pub(super) async fn show(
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
                            picked: picked_emoji(
                                "EMOJI",
                                &emoji.id,
                                Some(&emoji.name),
                                Some(&emoji.url),
                            ),
                            url: emoji.url,
                        }));
                        shown.extend(opened.stickers.into_iter().map(|sticker| ShownAsset {
                            banned: is_banned("STICKER", &sticker.id),
                            picked: picked_emoji(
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
                        picked: picked_emoji(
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
        text: texts(TEXTS),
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
