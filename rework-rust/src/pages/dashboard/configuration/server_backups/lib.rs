//! `/dashboard/{guild_id}/backups`: the copies of the server's roles, channels
//! and settings. What is being written is in the address (`?new=1`, `?import=1`).
mod copies;
mod routes;

use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    success,
};

use base::common::web::response::Failure;
use copies::{Backup, Card, Editor};
use formulaires::server_backups::{ImportedBackup, NewBackup};
use guild_backups as backups;
use pages_core::dashboard::{
    layout::page_frame,
    shared::{
        answers::{
            refusal_texts,
            route_answers::{path_with, read_long_answer, read_long_answer_or_say},
        },
        forms::htmx_forms::{check_action, is_from_htmx, moved_to, refused, with_failure_message},
        page::{
            member_visit::{Visit, render_page},
            page_links::link_to,
        },
        writing::translated_texts::{Texts, day, text, texts},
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
    "backups_restore_btn",
    "common_cancel",
    "common_delete",
    "common_error_occurred",
    "common_reason_no_permission",
];

#[derive(Default, Deserialize)]
pub struct Asked {
    new: Option<String>,
    import: Option<String>,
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
    text: Texts,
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

/// `POST /backups`: the bot reads the server on Discord and copies it.
pub async fn create_backup(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = Asked {
        new: Some(String::new()),
        import: None,
    };
    let sent = request.form::<NewBackup>(NewBackup::NAME);
    let mut form = match ValidationForm::try_form(sent, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return show(&engine, &visit, request, &asked, Some(Sent::New(form))).await,
    };
    if let Err(refusal) = visit.send_to_bot(Method::POST, PATH, &form.body()).await {
        form.forms_mut()
            .errors
            .push(refusal_texts::refusal_text(refusal));
        return show(&engine, &visit, request, &asked, Some(Sent::New(form))).await;
    }
    show_page_again(&engine, &visit, request, None).await
}

/// `POST /backups/import`: an exported copy, which the bot checks then keeps.
pub async fn import_backup(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = Asked {
        new: None,
        import: Some(String::new()),
    };
    let sent = request.form::<ImportedBackup>(ImportedBackup::NAME);
    let form = match ValidationForm::try_form(sent, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            return show(&engine, &visit, request, &asked, Some(Sent::Import(form))).await;
        }
    };
    let path = format!("{PATH}/import");
    if let Err(refusal) = visit.send_to_bot(Method::POST, &path, &form.body()).await {
        // The form stays as it is: the browser would forget the file it picked.
        let failure = Failure::refused(refusal.status, &refusal_texts::refusal_text(refusal));
        let page = format!("{}?import=1", link_to(visit.guild_id(), PATH));
        return Ok(refused(&request, failure, &page).await);
    }
    show_page_again(&engine, &visit, request, None).await
}

/// `POST /backups/{backup_id}/{change}`: `restore`, which the bot does, or
/// `delete`.
pub async fn change_backup(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = request.get_path("backup_id").unwrap_or_default();
    let (changed, said) = match request.get_path("change") {
        Some("restore") => {
            let path = format!("{PATH}/{}/restore", urlencoding::encode(id));
            let answer = visit.send_to_bot(Method::POST, &path, &json!({})).await;
            let changed = answer.map(|_| ()).map_err(|refusal| {
                Failure::refused(refusal.status, &refusal_texts::refusal_text(refusal))
            });
            (changed, Some(text("backups_restore_toast")))
        }
        Some("delete") => {
            let remove = backups::remove(
                visit.engine(),
                visit.member.clone(),
                path_with("backup_id", id)?,
            );
            let changed = read_long_answer_or_say::<Value>(remove)
                .await
                .map(|_| ())
                .map_err(|why| Failure::refused(StatusCode::BAD_REQUEST, &why));
            (changed, None)
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    if let Err(failure) = changed {
        let page = link_to(visit.guild_id(), PATH);
        return Ok(refused(&request, failure, &page).await);
    }
    show_page_again(&engine, &visit, request, said).await
}

/// The backups as they are then, with what there is to say.
async fn show_page_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    said: Option<String>,
) -> Result<Response, Failure> {
    let address = link_to(visit.guild_id(), PATH);
    if !is_from_htmx(&request.headers) {
        if let Some(said) = said {
            success!(request.notices => said);
        }
        return Ok(Redirect::to(&address).into_response());
    }
    let part = show(engine, visit, request, &Asked::default(), None).await?;
    let part = moved_to(part, &address);
    Ok(match said {
        Some(said) => with_failure_message(part, &said),
        None => part,
    })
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
    let page = BackupsPage {
        may_manage: visit.member.access.can_manage_settings(),
        address: link_to(id, PATH),
        api: format!("/api/dashboard/guilds/{id}{PATH}"),
        backups: backups.map(|backups| {
            backups
                .into_iter()
                .map(|backup| {
                    let date = day(&backup.created_at, &zone);
                    backup.shown(date)
                })
                .collect()
        }),
        import,
        editor,
        text: texts(TEXTS),
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "backups", &page))
}
