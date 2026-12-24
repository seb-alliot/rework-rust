//! `/dashboard/{guild_id}/security/sanctions/{tab}`, as `security/Sanctions.svelte`:
//! the sanctions given and their reports, the settings and the scales, the
//! appeals of the sanctioned, what Discord's own AutoMod stopped, and, out of
//! the tabs, the permissions waiting for an administrator's approval. `writes.rs`
//! says what is written from the lists, `appeal_writes.rs` from the appeals and
//! the approvals.
mod appeal_writes;
pub mod dossier;
pub mod labels;
mod routes;
pub mod rules;
pub mod saved;
mod tab_pages;
mod texts;
mod writes;

pub use routes::routes;
use runique::{
    axum::extract::rejection::PathRejection, http::request::Request as Page, prelude::*,
};

pub use self::{
    appeal_writes::{allow_again, decide_appeal, decide_approval, decide_item},
    writes::{
        change_picked, change_report, create_report, import, remove, restore, save_settings,
        switch_ban_notice, update_report,
    },
};

use self::{
    dossier::{Dossier, Reader},
    saved::Saved,
};
use crate::tab_pages::{
    admin_approval::Approvals,
    appeals::Appeals,
    history::{Asked, History},
    settings::Settings,
    trash::Trash,
};
use base::{common::web::response::Failure, discord::server_content::server};
use form_shared::page_form::PageForm;
use formulaires::security::CardSettings;
use guild_moderation::formulaires::AppealSettings;
use page_discord_logs::automod_triggers::{self, AutomodTriggers};
use pages_core::dashboard::{
    layout::page_frame,
    security::answers::blank,
    shared::{
        answers::route_answers::read_state,
        figures::measures::CountedTab,
        forms::htmx_forms::is_from_htmx,
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        people::{role_rights::RoleRights, shown_members::MemberFiles},
        writing::translated_texts::{Texts, text, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/security/sanctions.html";
/// All of it but its styles and its scripts: its header changes with the tab.
const PARTS: &str = "pages/dashboard/security/_sanctions.html";
const PATH: &str = "/security/sanctions";
const MODULE: &str = "sanctions";

/// The first is at the address of the page itself; `settings` is for who
/// writes the settings.
const TABS: [(&str, &str, &str); 4] = [
    ("sanctions", "sc_tab_history", "alert-triangle"),
    ("settings", "sc_tab_configuration", "settings"),
    ("appeals", "nav_ban_appeals", "gavel"),
    ("automod", "dam_tab", "shield-alert"),
];

/// Out of the tabs: reached from the filters and the old `/admin-lock`.
const ADMIN_APPROVAL: &str = "admin-approval";

/// The tab `name`, the first one for any other name.
fn tab_named(name: &str) -> &'static str {
    let mut tabs = TABS.iter().map(|(tab, ..)| *tab).chain([ADMIN_APPROVAL]);
    tabs.find(|tab| *tab == name).unwrap_or(TABS[0].0)
}

/// The address of `tab`, without its query.
fn address_of(tab: &str, guild_id: &str) -> String {
    let page = link_to(guild_id, PATH);
    if tab == TABS[0].0 {
        page
    } else {
        format!("{page}/{tab}")
    }
}

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

/// What `pages/dashboard/security/sanctions.html` shows.
#[derive(Serialize)]
struct SanctionsPage {
    guild_id: String,
    /// The name of the server, for the title of the page htmx puts in place.
    server: Option<String>,
    is_off: bool,
    modules: String,
    tabs: Vec<CountedTab>,
    tab: &'static str,
    /// The page, where its buttons are sent.
    page: String,
    /// The address of the tab, without its query, and that query.
    here: String,
    query: String,
    may_moderate: bool,
    is_admin: bool,
    history: Option<History>,
    dossier: Option<Dossier>,
    trash: Option<Trash>,
    settings: Option<Settings>,
    rights: Option<RoleRights>,
    appeals: Option<Appeals>,
    approvals: Option<Approvals>,
    automod: Option<AutomodTriggers>,
    text: Texts,
}

pub async fn sanctions(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    Query(asked): Query<Vec<(String, String)>>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let tab = in_path.ok().and_then(|Path(InPath { tab })| tab);
    let tab = tab_named(&tab.unwrap_or_default());
    show(&engine, &visit, request, tab, Asked(asked)).await
}

/// The page, or its parts for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    tab: &'static str,
    asked: Asked,
) -> Result<Response, Failure> {
    let Some((shell, state)) = page_frame::load(engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let access = visit.member.access;
    let may_configure = access.can_manage_settings() || state.may_configure("settings");
    let tab = match tab {
        "settings" if !may_configure => TABS[0].0,
        tab => tab,
    };
    let is_part = is_from_htmx(&request.headers);
    let id = visit.guild_id();
    let page_address = link_to(id, PATH);
    let here = address_of(tab, id);
    let api = format!("/api/dashboard/guilds/{id}");
    let members = MemberFiles::of(visit, &state);
    let may_moderate = access.can_manage_settings() || state.may_moderate(MODULE);
    let is_admin = access.can_manage_settings();
    let server = if is_part {
        let server = server::server(id).await.ok();
        server.and_then(|server| Some(server.as_ref().as_ref()?.name.clone()))
    } else {
        None
    };
    let mut page = SanctionsPage {
        guild_id: id.to_string(),
        server,
        // Each part has the switch of its module, as each Svelte page had.
        is_off: state.is_off(match tab {
            "appeals" => "ban_appeals",
            ADMIN_APPROVAL => "automod",
            _ => MODULE,
        }),
        modules: link_to(id, "/modules"),
        tabs: TABS
            .iter()
            .filter(|(each, ..)| *each != "settings" || may_configure)
            .map(|(each, label, icon)| CountedTab {
                label: text(label),
                icon,
                href: address_of(each, id),
                active: *each == tab,
                count: None,
            })
            .collect(),
        tab,
        page: page_address.clone(),
        here: here.clone(),
        query: asked.query(),
        may_moderate,
        is_admin,
        history: None,
        dossier: None,
        trash: None,
        settings: None,
        rights: None,
        appeals: None,
        approvals: None,
        automod: None,
        text: texts(texts::TEXTS),
    };
    match tab {
        "sanctions" => {
            let zone = visit.timezone(engine).await?;
            let (saved, trash) = tokio::join!(read_state::<Saved>(visit), async {
                if is_admin {
                    Trash::ask(visit, &zone).await
                } else {
                    None
                }
            });
            page.trash = trash;
            if let Some(saved) = saved {
                let viewer = visit.member.session.user_id.as_str();
                page.history = Some(History::of(
                    &saved.sanctions,
                    &saved.sanction_reports,
                    &asked,
                    &here,
                    viewer,
                    &members,
                    &zone,
                ));
                let opened = asked.one("sanction").and_then(|wanted| {
                    saved
                        .sanctions
                        .iter()
                        .find(|sanction| sanction.id == wanted)
                });
                if let Some(sanction) = opened {
                    let report = saved
                        .sanction_reports
                        .iter()
                        .find(|report| report.sanction_id.as_deref() == Some(&sanction.id));
                    let offered = rules::enabled_rules(&saved.regulation_rules);
                    let reader = Reader {
                        id: viewer,
                        may_moderate,
                        is_admin,
                        may_configure,
                    };
                    page.dossier = Some(
                        Dossier::ask(
                            visit,
                            &members,
                            sanction,
                            report,
                            &offered,
                            &reader,
                            asked.one("edit").is_some(),
                            asked.closed(&here),
                            asked.with(&here, "sanction", &sanction.id),
                            &api,
                            &zone,
                        )
                        .await
                        .sent_to(&page_address),
                    );
                }
            }
        }
        "settings" => {
            if let Some(saved) = read_state::<Saved>(visit).await {
                let (settings, rights) =
                    tokio::join!(Settings::ask(visit, &saved), RoleRights::ask(visit, MODULE));
                page.settings = Some(settings);
                page.rights = rights;
            }
        }
        "appeals" => {
            let zone = visit.timezone(engine).await?;
            page.appeals = Appeals::ask(visit, &members, &asked, &here, &zone).await;
        }
        "automod" => {
            let zone = visit.timezone(engine).await?;
            let days = automod_triggers::Asked {
                days: asked.one("days").unwrap_or_default().to_string(),
            };
            page.automod = AutomodTriggers::ask_at(visit, &days, &zone, here).await;
        }
        _ => {
            let zone = visit.timezone(engine).await?;
            page.approvals = Approvals::ask(visit, &asked, &here, &zone).await;
        }
    }
    let form = blank::<CardSettings>(&request, CardSettings::NAME);
    request.context.insert("cards_form", &form);
    let form = blank::<AppealSettings>(&request, AppealSettings::NAME);
    request.context.insert("appeals_form", &form);
    let (template, shell) = if is_part {
        (PARTS, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "sanctions", &page))
}
