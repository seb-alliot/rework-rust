//! The identifiers found in what the member pastes.
use runique::{
    axum::http::Method,
    http::request::Request as Page,
    prelude::{
        serde_json::{self, json},
        *,
    },
};

use super::{FOUND_PART, PATH, plan::Inspected, show_page_again, texts::FOUND_TEXTS};
use base_cache::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{Visit, render_page};
use forms_bot_migration::{Assignments, BotExport, SETTINGS, each_once};
use guild_core::journal;
use tools::{
    answers::refusal_texts,
    forms::htmx_forms::{refused, saying_for_information, why_refused, with_failure_message},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

/// What `_bot_migration_found_ids.html` shows.
#[derive(Serialize)]
struct FoundPage {
    address: String,
    candidates: Vec<Candidate>,
    settings: Vec<Setting>,
    form: Assignments,
    text: &'static Texts,
}

/// A channel or a role an export names.
#[derive(Serialize)]
struct Candidate {
    id: String,
    name: String,
    path: String,
    select_label: String,
}

#[derive(Serialize)]
struct Setting {
    id: &'static str,
    label: String,
}

/// `POST /migration/found`: what the bot found in an export, each beside the
/// settings it may fill. Nothing is written.
pub async fn show_found_ids(visit: Visit, request: Page) -> Result<Response, Failure> {
    let back = link_to(visit.guild_id(), PATH);
    let sent = request.form::<BotExport>(BotExport::NAME);
    let form = match ValidationForm::try_form(sent, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &back).await),
    };
    let Some(export) = form.content() else {
        let failure = Failure::refused(StatusCode::BAD_REQUEST, &text("mig_invalid_json"));
        return Ok(refused(&request, failure, &back).await);
    };
    let path = format!("{PATH}/inspect");
    let body = json!({ "export": export });
    let answer = match visit.send_to_bot(Method::POST, &path, &body).await {
        Ok(answer) => answer,
        Err(refusal) => {
            let failure = Failure::refused(refusal.status, &refusal_texts::refusal_text(refusal));
            return Ok(refused(&request, failure, &back).await);
        }
    };
    let Ok(Inspected { candidates }) = serde_json::from_value(answer) else {
        let failure = Failure::refused(StatusCode::BAD_GATEWAY, &text("common_read_failed"));
        return Ok(refused(&request, failure, &back).await);
    };
    let page = FoundPage {
        address: back,
        candidates: each_once(candidates)
            .into_iter()
            .map(|found| Candidate {
                select_label: text_with("mig_target_for", &[("name", &found.name)]),
                name: format!(
                    "{}{}",
                    if found.kind == "channel" { '#' } else { '@' },
                    found.name
                ),
                path: found.path,
                id: found.value,
            })
            .collect(),
        settings: SETTINGS
            .iter()
            .map(|(id, _, _, label)| Setting {
                id,
                label: text(label),
            })
            .collect(),
        form: request.form::<Assignments>(Assignments::NAME),
        text: kept_texts(FOUND_TEXTS),
    };
    let is_empty = page.candidates.is_empty();
    let part = render_page(request, FOUND_PART, None, "found", &page);
    Ok(if is_empty {
        saying_for_information(part, &text("mig_no_server_ids"))
    } else {
        part
    })
}

/// `POST /migration/assign`: the settings of the server filled from an export.
pub async fn assign_ids(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let id = visit.guild_id();
    let sent = request.form::<Assignments>(Assignments::NAME);
    let form = match ValidationForm::try_form(sent, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let failure = why_refused(form.forms());
            return Ok(refused(&request, failure, &link_to(id, PATH)).await);
        }
    };
    let filled = form.write(&engine.db, id).await?;
    forget_server_at_once(&engine, id).await;
    journal::note(
        &engine.db,
        &visit.member,
        journal::Entry {
            module: "Reprise",
            action: &format!("Reprise depuis un export : {} réglage(s)", filled.len()),
            details: &filled.join(", "),
            kind: "Settings",
            channel_id: None,
        },
    )
    .await;
    let said = text_with("mig_matched", &[("count", &filled.len().to_string())]);
    show_page_again(&engine, &visit, request, &said, with_failure_message).await
}
