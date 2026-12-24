//! What the page shows of the tab opened.
use chrono_tz::Tz;
use runique::{http::request::Request as Page, prelude::*};

use super::{
    Asked, MODULE, PARTS, PATH, TABS, TEMPLATE,
    page_answers::{TabAnswers, read_tab, read_waiting},
    saved_settings::Saved,
    texts::TEXTS,
};
use crate::{
    queues::{Jail, Jailed, Queues},
    shield::{Emergency, Shield, Waiting},
    vision::{Panel, UPLOAD_BATCH},
};
use base::common::web::response::Failure;
use formulaires::security::{CardSettings, ShieldPanel};
use page_settings_cards::{Card, setting_text};
use pages_core::dashboard::{
    layout::page_frame,
    security::answers::blank,
    shared::{
        figures::measures::CountedTab,
        forms::{
            form_choices::{self, Identity},
            htmx_forms::is_from_htmx,
        },
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        writing::translated_texts::{Texts, text, texts},
    },
};

/// What `pages/dashboard/security/anti_raid.html` shows.
#[derive(Serialize)]
struct AntiRaidPage {
    is_off: bool,
    modules: String,
    tabs: Vec<CountedTab>,
    tab: &'static str,
    /// The page, where its buttons are sent, and the address of the tab.
    page: String,
    here: String,
    /// The same with what it was asked, where its settings are sent.
    address: String,
    guild_id: String,
    /// The part the buttons that act at once bring back.
    acting: &'static str,
    /// What the tab was asked, which its buttons send back.
    user: String,
    list: String,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    may_manage: bool,
    /// The settings of the tab, saved together.
    cards: Vec<Card>,
    shield: Option<Shield>,
    emergency: Option<Emergency>,
    queues: Option<Queues>,
    vision: Option<Panel>,
    vision_failed: bool,
    upload_batch: usize,
    /// `jail`: those in it, and what the button of the jail does.
    jailed: Vec<Jailed>,
    jail_button: String,
    simulator: String,
}

/// The page, or its parts for htmx. `touched`: how many members the quarantine
/// just simulated would touch.
pub(super) async fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    tab: &'static str,
    asked: Asked,
    touched: Option<usize>,
) -> Result<Response, Failure> {
    let address = asked.address(visit.guild_id(), tab);
    let user = asked.user.unwrap_or_default();
    let list = asked.list;
    let is_vision = tab == "vision";
    let (shell, zone, settings, waiting) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        visit.timezone(engine),
        Saved::read(visit),
        read_waiting(visit),
    );
    let TabAnswers {
        lineage,
        overview,
        blocks,
        images,
    } = read_tab(visit, tab, &user, list.as_deref()).await;
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let id = visit.guild_id();
    let here = link_to(id, &format!("{PATH}/{tab}"));
    let may_manage = visit.member.access.can_manage_settings();

    let jails = waiting.jails.map(|jails| jails.jails).unwrap_or_default();
    let names = {
        let ids: Vec<&str> = jails.iter().map(|jail| jail.user_id.as_str()).collect();
        form_choices::members(visit, &ids).await
    };
    let jailed_count = jails.len();
    let queues = Queues::of(
        waiting
            .reports
            .map(|answer| answer.reports)
            .unwrap_or_default(),
        waiting
            .requests
            .map(|answer| answer.requests)
            .unwrap_or_default(),
        user.clone(),
        lineage,
        touched,
        settings
            .as_ref()
            .map_or(&[][..], |settings| settings.offered.as_slice()),
    );
    let waiting = queues.waiting();

    let content = settings.map(|settings| {
        let cards = settings.cards(tab);
        let config = &settings.answer.config;
        let is_detection = tab == "detection";
        let stats = settings.answer.report_stats.as_ref();
        let waiting = Waiting {
            reports: stats.map_or(0, |stats| stats.pending),
            invites: settings.answer.pending_invites,
            scam_images: settings.answer.scam_image_count,
        };
        let jailed = if tab == "jail" {
            jailed_shown(jails, &names, &zone)
        } else {
            Vec::new()
        };
        Content {
            may_manage,
            cards,
            shield: is_detection.then(|| Shield::of(config, &settings.channels)),
            emergency: is_detection.then(|| Emergency::of(config, waiting)),
            queues: (tab == "queues").then_some(queues),
            vision_failed: is_vision && overview.is_none(),
            vision: overview.map(|overview| {
                let opened = list.clone().map(|list| (list, images));
                Panel::of(overview, blocks, opened, &here, &settings.offered)
            }),
            upload_batch: UPLOAD_BATCH,
            jailed,
            jail_button: text(if setting_text(config, "jailRoleId").is_empty() {
                "arx_jail_create"
            } else {
                "arx_jail_repair"
            }),
            simulator: format!("{}?rule=scam", link_to(id, "/security/filters/simulator")),
        }
    });

    let page = AntiRaidPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        tabs: counted_tabs(id, tab, jailed_count, waiting),
        tab,
        page: link_to(id, PATH),
        here,
        address,
        guild_id: id.to_string(),
        acting: match tab {
            "detection" => "#raid-now",
            "vision" => "#raid-vision",
            _ => "#anti-raid",
        },
        user,
        list: list.unwrap_or_default(),
        content,
        text: texts(TEXTS),
    };
    let cards_form = blank::<CardSettings>(&request, CardSettings::NAME);
    let shield_form = blank::<ShieldPanel>(&request, ShieldPanel::NAME);
    request.context.insert("cards_form", &cards_form);
    request.context.insert("shield_form", &shield_form);
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PARTS, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "raid", &page))
}

fn jailed_shown(jails: Vec<Jail>, names: &HashMap<String, Identity>, zone: &Tz) -> Vec<Jailed> {
    let jails = jails.into_iter().map(|jail| {
        let name = names.get(&jail.user_id).map_or_else(
            || jail.user_id.clone(),
            |member| member.display_name.clone(),
        );
        Jailed::of(jail, name, zone)
    });
    jails.collect()
}

/// The tabs, with what waits in the jail and in the queues.
fn counted_tabs(id: &str, tab: &str, jailed_count: usize, waiting: usize) -> Vec<CountedTab> {
    TABS.iter()
        .map(|&(name, label, icon)| CountedTab {
            label: text(label),
            icon,
            href: link_to(id, &format!("{PATH}/{name}")),
            active: name == tab,
            count: match name {
                "jail" if jailed_count > 0 => Some(jailed_count.to_string()),
                "queues" if waiting > 0 => Some(if waiting > 99 {
                    "99+".to_string()
                } else {
                    waiting.to_string()
                }),
                _ => None,
            },
        })
        .collect()
}
