//! What the page shows of the tab opened.
use chrono_tz::Tz;
use runique::{http::request::Request as Page, prelude::*};

use super::{ADMIN_APPROVAL, MODULE, PARTS, PATH, TABS, TEMPLATE, address_of, rules, texts};
use crate::{
    dossier::{Dossier, Opening, Reader},
    saved::Saved,
    tab_pages::{
        admin_approval::Approvals,
        appeals::Appeals,
        history::{Asked, History},
        settings::Settings,
        trash::Trash,
    },
};
use base_discord::server_content::server;
use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame,
    people::{role_rights::RoleRights, shown_members::MemberFiles},
    security::answers::blank,
    visit::{
        member_visit::{Visit, render_page},
        network_origins::NetworkOrigins,
    },
};
use form_shared::page_form::PageForm;
use forms_settings_cards::CardSettings;
use guild_moderation::formulaires::AppealSettings;
use page_discord_logs::automod_triggers::{self, AutomodTriggers};
use state_answer::read_state;
use tools::{
    figures::measures::CountedTab,
    forms::htmx_forms::is_from_htmx,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text},
    },
};

/// What `pages/dashboard/security/sanctions.html` shows.
#[derive(Serialize)]
struct SanctionsPage<'a> {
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
    history: Option<History<'a>>,
    dossier: Option<Dossier>,
    trash: Option<Trash>,
    settings: Option<Settings>,
    rights: Option<RoleRights>,
    appeals: Option<Appeals>,
    approvals: Option<Approvals>,
    automod: Option<AutomodTriggers>,
    text: &'static Texts,
}

/// The page, or its parts for htmx.
pub(super) fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    tab: &'static str,
    asked: Asked,
) -> impl Future<Output = Result<Response, Failure>> {
    Box::pin(async move {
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
        let here = address_of(tab, id);
        let members = MemberFiles::of(visit, &state);
        let may_moderate = access.can_manage_settings() || state.may_moderate(MODULE);
        let is_admin = access.can_manage_settings();
        let server = if is_part { server_name(id).await } else { None };
        // The tab of the sanctions shows them from there.
        let saved: Option<Saved>;
        let mut page = SanctionsPage {
            guild_id: id.to_string(),
            server,
            // Each part has the switch of its module, as each Svelte page had.
            is_off: state.is_off(module_of(tab)),
            modules: link_to(id, "/modules"),
            tabs: tabs_of(tab, may_configure, id),
            tab,
            page: link_to(id, PATH),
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
            text: kept_texts(texts::TEXTS),
        };
        match tab {
            "sanctions" => {
                let zone = visit.timezone(engine).await?;
                let origins = NetworkOrigins::read(visit);
                let (read, origins, trash) =
                    tokio::join!(read_state::<Saved>(visit), origins, async {
                        if is_admin {
                            Trash::ask(visit, &zone).await
                        } else {
                            None
                        }
                    });
                page.trash = trash;
                saved = read;
                if let Some(saved) = &saved {
                    let reader = Reader {
                        id: &visit.member.session.user_id,
                        may_moderate,
                        is_admin,
                        may_configure,
                        may_transcribe: state.may_transcribe(access),
                    };
                    page.history = Some(History::of(
                        &saved.sanctions,
                        &saved.sanction_reports,
                        &asked,
                        &here,
                        reader.id,
                        &members,
                        &origins,
                        &zone,
                    ));
                    page.dossier =
                        opened_dossier(visit, &members, saved, &asked, &here, &reader, &zone).await;
                }
            }
            "settings" => {
                if let Some((settings, rights)) = Box::pin(settings_of(visit)).await {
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
                page.automod = automod_of(visit, &asked, &zone, here).await;
            }
            _ => {
                let zone = visit.timezone(engine).await?;
                page.approvals = Approvals::ask(visit, &asked, &here, &zone).await;
            }
        }
        insert_forms(&mut request);
        let (template, shell) = if is_part {
            (PARTS, None)
        } else {
            (TEMPLATE, Some(&shell))
        };
        Ok(render_page(request, template, shell, "sanctions", &page))
    })
}

fn module_of(tab: &str) -> &'static str {
    match tab {
        "appeals" => "ban_appeals",
        ADMIN_APPROVAL => "automod",
        _ => MODULE,
    }
}

async fn settings_of(visit: &Visit) -> Option<(Settings, Option<RoleRights>)> {
    let saved = read_state::<Saved>(visit).await?;
    Some(tokio::join!(
        Settings::ask(visit, &saved),
        RoleRights::ask(visit, MODULE)
    ))
}

/// What Discord's AutoMod stopped, over the days asked.
async fn automod_of(
    visit: &Visit,
    asked: &Asked,
    zone: &Tz,
    here: String,
) -> Option<AutomodTriggers> {
    let days = automod_triggers::Asked {
        days: asked.one("days").unwrap_or_default().to_string(),
    };
    AutomodTriggers::ask_at(visit, &days, zone, here).await
}

fn insert_forms(request: &mut Page) {
    let form = blank::<CardSettings>(request, CardSettings::NAME);
    request.context.insert("cards_form", &form);
    let form = blank::<AppealSettings>(request, AppealSettings::NAME);
    request.context.insert("appeals_form", &form);
}

async fn server_name(guild_id: &str) -> Option<String> {
    let server = server::server(guild_id).await.ok()?;
    Some(server.as_ref().as_ref()?.name.clone())
}

fn tabs_of(open: &str, may_configure: bool, guild_id: &str) -> Vec<CountedTab> {
    TABS.iter()
        .filter(|(each, ..)| *each != "settings" || may_configure)
        .map(|(each, label, icon)| CountedTab {
            label: text(label),
            icon,
            href: address_of(each, guild_id),
            active: *each == open,
            count: None,
        })
        .collect()
}

/// The dossier of the sanction the address names, when it is one of them.
async fn opened_dossier(
    visit: &Visit,
    members: &MemberFiles<'_>,
    saved: &Saved,
    asked: &Asked,
    here: &str,
    reader: &Reader<'_>,
    zone: &Tz,
) -> Option<Dossier> {
    let wanted = asked.one("sanction")?;
    let sanction = saved.sanctions.iter().find(|one| one.id == wanted)?;
    let report = saved
        .sanction_reports
        .iter()
        .find(|report| report.sanction_id.as_deref() == Some(&sanction.id));
    let id = visit.guild_id();
    let rules = rules::enabled_rules(&saved.regulation_rules);
    let api = format!("/api/dashboard/guilds/{id}");
    let opening = Opening {
        sanction,
        report,
        offered: &rules,
        reader,
        wants_edit: asked.one("edit").is_some(),
        closes_to: asked.closed(here),
        opened: asked.with(here, "sanction", &sanction.id),
        api: &api,
    };
    let dossier = Dossier::ask(visit, members, opening, zone);
    Some(dossier.await.sent_to(&link_to(id, PATH)))
}
