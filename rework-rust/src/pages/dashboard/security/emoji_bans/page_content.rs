//! What the page shows of the rules and of the servers to refuse.
use std::collections::HashSet;

use runique::{http::request::Request as Page, prelude::*};

use super::{
    Asked, FRAGMENT, MODULE, NEW_RULE, TAB, TEMPLATE, address,
    answers::{Answer, Rule},
    rules::{ACTIONS, Action, ShownRule, actions, new_rule, picked_emoji, shown_rule},
    texts::TEXTS,
};
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    security::filter_tabs::{FILTERS, filter_page, filter_tabs},
    visit::member_visit::{Visit, render_page},
};
use guild_automod::{
    emoji_bans::{
        self,
        other_servers::{self, Assets, FoundServer},
    },
    formulaires::EmojiBan,
};
use guild_core::access::Own;
use tools::{
    answers::route_answers::read_answer,
    figures::measures::PageTab,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

/// What `pages/dashboard/security/emoji_bans.html` shows.
#[derive(Serialize)]
struct EmojiBansPage {
    is_off: bool,
    module: PageModule,
    tabs: Vec<PageTab>,
    /// This page with its search, where its forms are sent.
    here: String,
    /// The same without its search: where a rule is taken out.
    rules: String,
    /// `None` when the rules can't be read.
    content: Option<Content>,
    text: &'static Texts,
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
    let (shell, answer, servers, assets) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, FILTERS, &request.headers),
        read_answer::<Answer>(emoji_bans::read(visit.engine(), Own(visit.member.clone()))),
        async {
            if query.is_empty() {
                None
            } else {
                let found = other_servers::search(&engine.db, &visit.member, &query).await;
                read_or_log(found)
            }
        },
        async {
            let source = source.as_deref()?;
            let assets = other_servers::assets_of(&engine.db, &visit.member, source).await;
            read_or_log(assets)
        },
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
    let content = answer.map(|answer| {
        let banned = Banned::of(&answer.rules);
        let servers = (!query.is_empty()).then(|| {
            let mut assets = assets;
            let found = servers.unwrap_or_default();
            found
                .into_iter()
                .map(|server| {
                    let is_open = source.as_deref() == Some(server.guild_id.as_str());
                    let opened = if is_open { assets.take() } else { None };
                    let toggled = (!is_open).then_some(server.guild_id.as_str());
                    let toggle = address(id, &query, toggled);
                    ShownServer::of(server, opened, is_open, toggle, &banned)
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
        Content {
            may_manage,
            actions: actions(),
            jail_configured: answer.jail_configured,
            query: query.clone(),
            servers,
            rules_title,
            rules: answer.rules.into_iter().map(shown_rule).collect(),
        }
    });
    let page = EmojiBansPage {
        is_off: state.is_off(MODULE),
        module: PageModule::of(&state, id, MODULE, FILTERS),
        tabs: filter_tabs(id, TAB),
        here: address(id, &query, source.as_deref()),
        rules: filter_page(id, TAB),
        content,
        text: kept_texts(TEXTS),
    };
    let mut form = sent.unwrap_or_else(|| new_rule(&request));
    let choices = ACTIONS.map(|(value, label)| (value.to_string(), text(label)));
    let form_fields = form.forms_mut();
    form_fields.field_choices("action", &text("eb_sanction"), choices.into());
    for name in ["action", "duration_min", "key"] {
        form_fields.field_disabled(name, !may_manage);
    }
    request.context.insert(NEW_RULE, &form);
    let template = if shell.is_some() { TEMPLATE } else { FRAGMENT };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "emojis",
        &page,
    ))
}

/// The page opens without what Discord or the database didn't give.
fn read_or_log<T>(read: Result<T, Failure>) -> Option<T> {
    read.inspect_err(|error| tracing::warn!(?error, "serveurs des emojis non lus"))
        .ok()
}

/// What the rules refuse already: its kind and its key.
struct Banned<'a>(HashSet<(&'a str, &'a str)>);

impl<'a> Banned<'a> {
    fn of(rules: &'a [Rule]) -> Self {
        let rules = rules.iter();
        Self(
            rules
                .map(|rule| (rule.kind.as_str(), rule.key.as_str()))
                .collect(),
        )
    }

    fn holds(&self, kind: &str, key: &str) -> bool {
        self.0.contains(&(kind, key))
    }
}

impl ShownServer {
    fn of(
        server: FoundServer,
        opened: Option<Assets>,
        is_open: bool,
        toggle: String,
        banned: &Banned<'_>,
    ) -> Self {
        let mut assets = Vec::new();
        if let Some(opened) = opened {
            let emojis = opened.emojis.into_iter().map(|emoji| ShownAsset {
                title: format!(":{}:", emoji.name),
                ..ShownAsset::of("EMOJI", &emoji.id, emoji.name, emoji.url, banned)
            });
            assets.extend(emojis);
            let stickers = opened.stickers.into_iter();
            assets.extend(stickers.map(|sticker| {
                ShownAsset::of("STICKER", &sticker.id, sticker.name, sticker.url, banned)
            }));
        }
        Self {
            banned: banned.holds("SOURCE_GUILD", &server.guild_id),
            picked: picked_emoji(
                "SOURCE_GUILD",
                &server.guild_id,
                Some(&server.name),
                server.icon_url.as_deref(),
            ),
            kotbo_present: server.kotbo_present,
            toggle,
            is_open,
            assets,
            name: server.name,
            icon_url: server.icon_url,
        }
    }
}

impl ShownAsset {
    fn of(kind: &str, id: &str, name: String, url: String, banned: &Banned<'_>) -> Self {
        Self {
            banned: banned.holds(kind, id),
            picked: picked_emoji(kind, id, Some(&name), Some(&url)),
            title: name,
            url,
        }
    }
}
