//! What the page shows of the tags.
use runique::{http::request::Request as Page, prelude::*};

use super::{
    Asked, MODULE, PARTS, TAB, TEMPLATE,
    bot_answers::{Answer, Events},
    shown_content::{Around, Content, content_of},
    shown_rules::aimed_at,
    texts::TEXTS,
};
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    security::{
        answers::blank,
        filter_tabs::{FILTERS, filter_page, filter_tabs},
    },
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use guild_automod::{
    formulaires::{TagAutomodSettings, TagRule},
    tag_automod::{self, events},
};
use guild_core::access::Own;
use tools::{
    answers::route_answers::{query_in, read_answer},
    figures::measures::PageTab,
    forms::htmx_forms::is_from_htmx,
    writing::{kept_texts::kept_texts, translated_texts::Texts},
};

/// The journal, by pages of this many; the bot gives 100 at most.
pub(super) const EVENTS_PAGE: u32 = 20;

pub(super) const MOST_EVENTS: u32 = 100;

/// What `pages/dashboard/security/tag_automod.html` shows.
#[derive(Serialize)]
struct TagsPage {
    is_off: bool,
    module: PageModule,
    tabs: Vec<PageTab>,
    /// The page, under which its forms are sent.
    here: String,
    content: Option<Content>,
    text: &'static Texts,
}

/// The page, or its parts for htmx.
pub(super) fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    asked: Asked,
) -> impl Future<Output = Result<Response, Failure>> {
    Box::pin(async move {
        let shown_events = asked
            .events
            .unwrap_or(EVENTS_PAGE)
            .clamp(EVENTS_PAGE, MOST_EVENTS);
        let events_path = format!("/tag-automod/events?limit={shown_events}");
        let (shell, answer, events, channels, roles, zone, target) = tokio::join!(
            page_frame::load(engine, &visit.member, FILTERS),
            read_answer::<Answer>(tag_automod::overview::read(
                visit.engine(),
                Own(visit.member.clone())
            )),
            read_answer::<Events>(async {
                events::read(
                    visit.engine(),
                    Own(visit.member.clone()),
                    query_in(&events_path)?,
                )
                .await
            }),
            server_choices::text_channels(visit),
            server_choices::roles(visit),
            visit.timezone(engine),
            aimed_at(visit, asked.server.as_deref()),
        );
        let Some((shell, state)) = shell? else {
            return Ok(StatusCode::NOT_FOUND.into_response());
        };
        let zone = zone?;
        let id = visit.guild_id();
        let here = filter_page(id, TAB);
        let may_manage = visit.member.access.can_manage_settings() || state.may_configure(MODULE);
        let content = answer.map(|answer| {
            content_of(
                answer,
                Around {
                    visit,
                    asked: &asked,
                    here: &here,
                    zone: &zone,
                    may_manage,
                    events_asked: shown_events,
                    events,
                    channels,
                    roles,
                    target,
                },
            )
        });
        let page = TagsPage {
            is_off: state.is_off(MODULE),
            module: PageModule::of(&state, id, MODULE, FILTERS),
            tabs: filter_tabs(id, TAB),
            here,
            content,
            text: kept_texts(TEXTS),
        };
        let settings_form = blank::<TagAutomodSettings>(&request, TagAutomodSettings::NAME);
        request.context.insert("settings_form", &settings_form);
        let rule_form = blank::<TagRule>(&request, TagRule::NAME);
        request.context.insert("rule_form", &rule_form);
        let (template, shell) = if is_from_htmx(&request.headers) {
            (PARTS, None)
        } else {
            (TEMPLATE, Some(&shell))
        };
        Ok(render_page(request, template, shell, "tags", &page))
    })
}
