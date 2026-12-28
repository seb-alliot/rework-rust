//! The files sent as proofs.
use runique::{http::request::Request as Page, prelude::*};

use super::adding;
use crate::{address_of, writes::in_path};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::visit::member_visit::{OwnVisit, Visit};
use guild_core::access::Own;
use guild_moderation::{formulaires::EvidenceFile, written_reports::evidence_files};
use tools::{
    answers::route_answers::{path_with, read_answer_or_why},
    forms::htmx_forms::{accepted, check_action, refused},
    writing::translated_texts::text,
};

#[derive(Deserialize)]
struct Kept {
    id: String,
}

/// `POST /security/sanctions/evidence/files`: keeps the file, whose link goes in the
/// report.
pub async fn add_file(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    match keep(&visit, &request).await {
        Ok(id) => {
            let nothing = StatusCode::NO_CONTENT.into_response();
            Ok(adding(nothing, &[format!("/sanction-evidence/{id}")]))
        }
        Err(why) => {
            let back = address_of("", visit.guild_id());
            Ok(refused(&request, why, &back).await)
        }
    }
}

/// The identifier of the file sent, once it is kept.
async fn keep(visit: &Visit, request: &Page) -> Result<String, Failure> {
    let form = accepted::<EvidenceFile>(request, EvidenceFile::NAME).await?;
    let member = Own(visit.member.clone());
    let body = JsonBody(form.as_sent());
    let kept = Box::pin(evidence_files::add(visit.engine(), member, body)).await?;
    let kept = read_answer_or_why::<Kept>(async { kept }).await;
    kept.map(|kept| kept.id)
        .map_err(|_| Failure::refused(StatusCode::BAD_GATEWAY, &text("sei_upload_error")))
}

/// `POST /security/sanctions/evidence/files/{file_id}/remove`: its link was taken out of
/// the report. One that is already gone, or can't be removed, isn't said.
pub async fn remove_file(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    check_action(&request).await?;
    let member = Own(visit.member.clone());
    let file = path_with("file_id", &in_path(&request, "file_id"))?;
    if evidence_files::remove(visit.engine(), member, file)
        .await
        .is_err()
    {
        tracing::debug!("fichier de preuve déjà supprimé, ou gardé");
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}
