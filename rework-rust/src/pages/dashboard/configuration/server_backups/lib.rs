//! `/dashboard/{guild_id}/backups`: the copies of the server's roles, channels
//! and settings. What is being written is in the address (`?new=1`, `?import=1`,
//! `?restore={id}`).
mod copies;
mod restoring;
mod routes;
mod writes;

use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use base_web::response::Failure;
use copies::{Backup, Card, Editor};
use dashboard_frame::{
    layout::page_frame,
    visit::member_visit::{Visit, render_page},
};
use forms_server_backups::{ImportedBackup, NewBackup};
use guild_backups as backups;
use restoring::Restoring;
use tools::{
    answers::route_answers::read_long_answer,
    forms::htmx_forms::is_from_htmx,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, day},
    },
};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/configuration/server_backups.html";

/// What the buttons and the form change, for htmx.
const PART: &str = "pages/dashboard/configuration/_server_backups_content.html";

const PATH: &str = "/backups";

const TEXTS: &[&str] = &[
    "backups_create_modal_title",
    "backups_create_submit",
    "backups_creating_desc",
    "backups_empty_btn",
    "backups_empty_desc",
    "backups_empty_title",
    "backups_export_btn",
    "backups_field_desc",
    "backups_field_file",
    "backups_field_include",
    "backups_field_name",
    "backups_field_name_optional",
    "backups_import_modal_title",
    "backups_import_section_btn",
    "backups_import_section_desc",
    "backups_import_section_title",
    "backups_import_submit",
    "backups_messages_days",
    "backups_new_btn",
    "backups_opt_messages_default_off",
    "backups_page_desc",
    "backups_page_title",
    "backups_preset_badge",
    "backups_preview_loading",
    "backups_restore_btn",
    "backups_restore_modal_title",
    "backups_restore_warning",
    "common_cancel",
    "common_close",
    "common_delete",
    "common_error_occurred",
    "common_reason_no_permission",
];

#[derive(Default, Deserialize)]
pub struct Asked {
    new: Option<String>,
    import: Option<String>,
    restore: Option<String>,
}

/// The form that was refused, drawn again with what it says.
enum Sent {
    New(NewBackup),
    Import(ImportedBackup),
}

/// What `pages/dashboard/configuration/server_backups.html` shows.
#[derive(Serialize)]
struct BackupsPage {
    may_manage: bool,
    address: String,
    /// Of the exports, which the browser downloads from the bot.
    api: String,
    /// `None` when the bot doesn't answer.
    backups: Option<Vec<Card>>,
    editor: Option<Editor>,
    import: Option<ImportedBackup>,
    restoring: Option<Restoring>,
    text: &'static Texts,
}

pub async fn backups(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, &asked, None).await
}

/// The page, or its part for htmx. `sent`: what was refused.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
    sent: Option<Sent>,
) -> Result<Response, Failure> {
    let (shell, backups, zone) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read_long_answer::<Vec<Backup>>(backups::read(visit.engine(), visit.member.clone())),
        visit.timezone(engine),
    );
    let Some((shell, _)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let id = visit.guild_id();
    let may_write = backups.is_some();
    let (sent_new, sent_import) = match sent {
        Some(Sent::New(form)) => (Some(form), None),
        Some(Sent::Import(form)) => (None, Some(form)),
        None => (None, None),
    };
    let import = (may_write && asked.import.is_some()).then(|| {
        sent_import.unwrap_or_else(|| request.form::<ImportedBackup>(ImportedBackup::NAME))
    });
    let editor = (may_write && asked.new.is_some()).then(|| {
        Editor::around(sent_new.unwrap_or_else(|| {
            let mut form = request.form::<NewBackup>(NewBackup::NAME);
            form.show_usual();
            form
        }))
    });
    let backups: Option<Vec<Card>> = backups.map(|backups| {
        backups
            .into_iter()
            .map(|backup| {
                let date = day(&backup.created_at, &zone);
                backup.shown(date)
            })
            .collect()
    });
    let restored = asked.restore.as_deref().zip(backups.as_ref());
    let restoring = restored.and_then(|(asked, backups)| {
        let backup = backups.iter().find(|backup| backup.id == asked)?;
        Some(Restoring::of(id, &backup.id, &backup.name))
    });
    let page = BackupsPage {
        may_manage: visit.member.access.can_manage_settings(),
        address: link_to(id, PATH),
        api: format!("/api/dashboard/guilds/{id}{PATH}"),
        backups,
        restoring,
        import,
        editor,
        text: kept_texts(TEXTS),
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "backups", &page))
}
