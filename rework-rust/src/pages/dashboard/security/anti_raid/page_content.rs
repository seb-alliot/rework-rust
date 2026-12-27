//! What the page shows of the tab opened.
use chrono_tz::Tz;
use runique::{http::request::Request as Page, prelude::*};

use super::{
    Asked, MODULE, PARTS, PATH, TABS, TEMPLATE,
    page_answers::{TabAnswers, read_tab, read_waiting},
    saved_settings::Saved,
    settings, settings_apart,
    texts::TEXTS,
};
use crate::{
    queues::{Jail, Jailed, Queues},
    shield::{Emergency, Shield, Waiting},
    vision::{Panel, UPLOAD_BATCH},
};
use base_web::response::Failure;
use dashboard_frame::{
    layout::{page_frame, page_module::PageModule},
    security::answers::blank,
    visit::member_visit::{Visit, render_page},
};
use forms_settings_cards::CardSettings;
use forms_shield_panel::ShieldPanel;
use named_members::Identity;
use page_settings_cards::{Card, Config, is_on, setting_text};
use tools::{
    figures::measures::CountedTab,
    forms::htmx_forms::is_from_htmx,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

/// What `pages/dashboard/security/anti_raid.html` shows.
#[derive(Serialize)]
struct AntiRaidPage {
    is_off: bool,
    module: PageModule,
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
    text: &'static Texts,
}

#[derive(Serialize)]
struct Content {
    may_manage: bool,
    /// The settings of the tab, saved together.
    cards: Vec<Card>,
    /// `scams` and `invites`: the cards that have a form of their own.
    transparency: Option<Card>,
    invitation: Option<Card>,
    /// `vision`: what to say of the filter while it is off.
    filter_off: String,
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
pub(super) fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    tab: &'static str,
    asked: Asked,
    touched: Option<usize>,
) -> impl Future<Output = Result<Response, Failure>> {
    Box::pin(async move {
        let address = asked.address(visit.guild_id(), tab);
        let user = asked.user.unwrap_or_default();
        let list = asked.list;
        let is_vision = tab == "vision";
        let (shell, zone, settings, waiting, tab_answers) = tokio::join!(
            page_frame::load(engine, &visit.member, PATH),
            visit.timezone(engine),
            Saved::read(visit),
            read_waiting(visit),
            read_tab(visit, tab, &user, list.as_deref()),
        );
        let TabAnswers {
            lineage,
            overview,
            blocks,
            images,
        } = tab_answers;
        let transparency = match &settings {
            Some(settings) if tab == "scams" => settings_apart::transparency(visit, settings).await,
            _ => None,
        };
        let Some((shell, state)) = shell? else {
            return Ok(StatusCode::NOT_FOUND.into_response());
        };
        let zone = zone?;
        let id = visit.guild_id();
        let here = link_to(id, &format!("{PATH}/{tab}"));
        let may_manage = visit.member.access.can_manage_settings();

        let jails = waiting.jails.map(|jails| jails.jails).unwrap_or_default();
        let ids: Vec<&str> = jails.iter().map(|jail| jail.user_id.as_str()).collect();
        let names = named_members::members(visit, &ids).await;

        let jailed_count = jails.len();
        let reports = waiting.reports.map(|answer| answer.reports);
        let requests = waiting.requests.map(|answer| answer.requests);
        let queues = Queues::of(
            reports.unwrap_or_default(),
            requests.unwrap_or_default(),
            user.clone(),
            lineage,
            touched,
            settings
                .as_ref()
                .map_or(&[][..], |settings| settings.offered.as_slice()),
        );
        let waiting = queues.waiting();

        let content = settings.map(|saved| {
            let cards = saved.cards(tab);
            let config = &saved.answer.config;
            let is_detection = tab == "detection";
            let jailed = if tab == "jail" {
                jailed_shown(jails, &names, &zone)
            } else {
                Vec::new()
            };
            Content {
                may_manage,
                cards,
                transparency,
                invitation: (tab == "invites").then(|| settings::invitation(&saved.places())),
                filter_off: filter_off(is_vision, config),
                shield: is_detection.then(|| Shield::of(config, &saved.channels)),
                emergency: is_detection.then(|| Emergency::of(config, &waiting_in(&saved))),
                queues: (tab == "queues").then_some(queues),
                vision_failed: is_vision && overview.is_none(),
                vision: overview.map(|overview| {
                    let opened = list.clone().map(|list| (list, images));
                    Panel::of(overview, blocks, opened, &here, &saved.offered)
                }),
                upload_batch: UPLOAD_BATCH,
                jailed,
                jail_button: jail_button(config),
                simulator: format!("{}?rule=scam", link_to(id, "/security/filters/simulator")),
            }
        });

        let page = AntiRaidPage {
            is_off: state.is_off(MODULE),
            module: PageModule::of(&state, id, MODULE, PATH),
            tabs: counted_tabs(id, tab, jailed_count, waiting),
            tab,
            page: link_to(id, PATH),
            here,
            address,
            guild_id: id.to_string(),
            acting: acting_part(tab),
            user,
            list: list.unwrap_or_default(),
            content,
            text: kept_texts(TEXTS),
        };
        insert_forms(&mut request);
        let (template, shell) = if is_from_htmx(&request.headers) {
            (PARTS, None)
        } else {
            (TEMPLATE, Some(&shell))
        };
        Ok(render_page(request, template, shell, "raid", &page))
    })
}

/// The jail is made once, then put right.
fn jail_button(config: &Config) -> String {
    text(if setting_text(config, "jailRoleId").is_empty() {
        "arx_jail_create"
    } else {
        "arx_jail_repair"
    })
}

/// What to say of the filter of the images while it is off, in its tab.
fn filter_off(is_vision: bool, config: &Config) -> String {
    if is_vision && !is_on(config, "visionEnabled") {
        text_with("dfb_title", &[("name", &text("dfb_name_vision"))])
    } else {
        String::new()
    }
}

/// What waits to be reviewed, beside the emergency buttons.
fn waiting_in(saved: &Saved) -> Waiting {
    let stats = saved.answer.report_stats.as_ref();
    Waiting {
        reports: stats.map_or(0, |stats| stats.pending),
        invites: saved.answer.pending_invites,
        scam_images: saved.answer.scam_image_count,
    }
}

fn acting_part(tab: &str) -> &'static str {
    match tab {
        "detection" => "#raid-now",
        "vision" => "#raid-vision",
        "scams" => "#raid-transparency",
        _ => "#anti-raid",
    }
}

fn insert_forms(request: &mut Page) {
    let form = blank::<CardSettings>(request, CardSettings::NAME);
    request.context.insert("cards_form", &form);
    let form = blank::<ShieldPanel>(request, ShieldPanel::NAME);
    request.context.insert("shield_form", &form);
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
