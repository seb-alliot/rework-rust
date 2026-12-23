//! `/dashboard/{guild_id}/security/sanctions/{tab}`, as `security/Sanctions.svelte`:
//! the sanctions given and their reports, the settings and the scales, the
//! appeals of the sanctioned, what Discord's own AutoMod stopped, and, out of
//! the tabs, the permissions waiting for an administrator's approval.
mod admin_approval;
mod appeals;
pub(in crate::pages) mod dossier;
mod history;
pub(in crate::pages) mod labels;
pub(in crate::pages) mod rules;
pub(in crate::pages) mod saved;
mod settings;
mod texts;
mod trash;

use runique::{axum::extract::rejection::PathRejection, prelude::*};

use self::{
    admin_approval::Approvals,
    appeals::Appeals,
    dossier::{Dossier, Reader},
    history::{Asked, History},
    saved::Saved,
    settings::Settings,
    trash::Trash,
};
use crate::common::response::Failure;
use crate::pages::dashboard::shared::route_answers::read_state;
use crate::pages::dashboard::{
    layout::page_frame,
    moderation::discord_logs::automod_triggers::{self, AutomodTriggers},
    shared::{
        measures::CountedTab,
        member_visit::Visit,
        page_links::link_to,
        role_rights::RoleRights,
        shown_members::MemberFiles,
        translated_texts::{Texts, text, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/security/sanctions.html";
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

#[derive(Deserialize)]
pub struct InPath {
    tab: Option<String>,
}

/// What `pages/dashboard/security/sanctions.html` shows.
#[derive(Serialize)]
struct SanctionsPage {
    is_off: bool,
    modules: String,
    tabs: Vec<CountedTab>,
    tab: &'static str,
    here: String,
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
) -> Result<Response, Failure> {
    let asked = Asked(asked);
    let asked_tab = in_path
        .ok()
        .and_then(|Path(InPath { tab })| tab)
        .unwrap_or_default();
    let Some((shell, state)) = page_frame::load(&engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let access = visit.member.access;
    let may_configure = access.can_manage_settings() || state.may_configure("settings");
    let tab = if asked_tab == ADMIN_APPROVAL {
        ADMIN_APPROVAL
    } else {
        TABS.iter()
            .map(|(tab, ..)| *tab)
            .find(|tab| *tab == asked_tab && (*tab != "settings" || may_configure))
            .unwrap_or("sanctions")
    };
    let id = visit.guild_id();
    let page_address = link_to(id, PATH);
    let here = if tab == "sanctions" {
        page_address.clone()
    } else {
        format!("{page_address}/{tab}")
    };
    let api = format!("/api/dashboard/guilds/{id}");
    let members = MemberFiles::of(&visit, &state);
    let may_moderate = access.can_manage_settings() || state.may_moderate(MODULE);
    let is_admin = access.can_manage_settings();
    let mut page = SanctionsPage {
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
                href: if *each == "sanctions" {
                    page_address.clone()
                } else {
                    format!("{page_address}/{each}")
                },
                active: *each == tab,
                count: None,
            })
            .collect(),
        tab,
        here: here.clone(),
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
            let zone = visit.timezone(&engine).await?;
            let (saved, trash) = tokio::join!(read_state::<Saved>(&visit), async {
                if is_admin {
                    Trash::ask(&visit, &zone).await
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
                    let offered = rules::offered(&saved.regulation_rules);
                    let reader = Reader {
                        id: viewer,
                        may_moderate,
                        is_admin,
                        may_configure,
                    };
                    page.dossier = Some(
                        Dossier::ask(
                            &visit,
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
                        .await,
                    );
                }
            }
        }
        "settings" => {
            if let Some(saved) = read_state::<Saved>(&visit).await {
                let (settings, rights) = tokio::join!(
                    Settings::ask(&visit, &saved),
                    RoleRights::ask(&visit, MODULE)
                );
                page.settings = Some(settings);
                page.rights = rights;
            }
        }
        "appeals" => {
            let zone = visit.timezone(&engine).await?;
            page.appeals = Appeals::ask(&visit, &members, &asked, &here, &zone).await;
        }
        "automod" => {
            let zone = visit.timezone(&engine).await?;
            let days = automod_triggers::Asked {
                days: asked.one("days").unwrap_or_default().to_string(),
            };
            page.automod = AutomodTriggers::ask_at(&visit, &days, &zone, here).await;
        }
        _ => {
            let zone = visit.timezone(&engine).await?;
            page.approvals = Approvals::ask(&visit, &asked, &here, &zone).await;
        }
    }
    Ok(visit.show(TEMPLATE, &shell, "sanctions", &page).await)
}
