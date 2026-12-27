//! What the page writes: a new copy, an imported one, a restoration or a deletion.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    success, warning,
};

use super::{Asked, PATH, Sent, show};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use forms_server_backups::{ImportedBackup, NewBackup};
use guild_backups as backups;
use tools::{
    answers::{
        refusal_texts,
        route_answers::{path_with, read_long_answer_or_say},
    },
    forms::htmx_forms::{
        check_action, is_from_htmx, moved_to, refused, saying_partly, with_failure_message,
    },
    page::page_links::link_to,
    writing::translated_texts::{number, text, text_with},
};

/// What is said once the page is shown again.
enum Said {
    Done(String),
    /// It went through in part.
    Partly(String),
}

/// `POST /backups`: the bot reads the server on Discord and copies it.
pub async fn create_backup(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = Asked {
        new: Some(String::new()),
        ..Asked::default()
    };
    let sent = request.form::<NewBackup>(NewBackup::NAME);
    let mut form = match ValidationForm::try_form(sent, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return show(&engine, &visit, request, &asked, Some(Sent::New(form))).await,
    };
    match visit.send_to_bot(Method::POST, PATH, &form.body()).await {
        Ok(created) => {
            let said = hidden_channels(&created).map(Said::Partly);
            show_page_again(&engine, &visit, request, said).await
        }
        Err(refusal) => {
            form.forms_mut()
                .errors
                .push(refusal_texts::refusal_text(refusal));
            show(&engine, &visit, request, &asked, Some(Sent::New(form))).await
        }
    }
}

/// What to say of the channels the bot couldn't see, which aren't in the `created` copy.
fn hidden_channels(created: &Value) -> Option<String> {
    let hidden = created["hiddenChannelsCount"].as_i64()?;
    (hidden > 0).then(|| text_with("backups_hidden_channels", &[("count", &number(hidden))]))
}

/// `POST /backups/import`: an exported copy, which the bot checks then keeps.
pub async fn import_backup(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = Asked {
        import: Some(String::new()),
        ..Asked::default()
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
            (changed, Some(Said::Done(text("backups_restore_toast"))))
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
    said: Option<Said>,
) -> Result<Response, Failure> {
    let address = link_to(visit.guild_id(), PATH);
    if !is_from_htmx(&request.headers) {
        match said {
            Some(Said::Done(said)) => {
                success!(request.notices => said);
            }
            Some(Said::Partly(said)) => {
                warning!(request.notices => said);
            }
            None => {}
        }
        return Ok(Redirect::to(&address).into_response());
    }
    let part = show(engine, visit, request, &Asked::default(), None).await?;
    let part = moved_to(part, &address);
    Ok(match said {
        Some(Said::Done(said)) => with_failure_message(part, &said),
        Some(Said::Partly(said)) => saying_partly(part, &said),
        None => part,
    })
}
