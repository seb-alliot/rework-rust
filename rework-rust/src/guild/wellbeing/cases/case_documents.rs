//! `/wellbeing/cases/{case_id}/attachments`: documents of Google Drive. Their link alone
//! is kept, sealed: who opens the file is settled in Drive.
use reqwest::Url;
use runique::sea_orm::TransactionTrait;
use runique::{
    prelude::*,
    translation::{Lang, tf},
};

use super::{
    CaseInPath,
    case_record::{add_events, context, locked, mark_case_active},
    whole_case::case_answer,
};
use crate::{Cell, refused, sealed};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::{cut_text, text};
use entities_support::wellbeing_case_attachment::{ActiveModel, Column, Entity};
use guild_core::access::Own;

const MOST_DOCUMENTS: u64 = 20;
const LONGEST_LINK: usize = 500;
const LONGEST_LABEL: usize = 120;
/// Drive, and the editors of its documents.
const DRIVE: [&str; 2] = ["drive.google.com", "docs.google.com"];

#[derive(Deserialize)]
pub struct DocumentInPath {
    case_id: String,
    attachment_id: String,
}

/// Whether `link` leads to Drive, without a name or a password in it.
fn is_drive_link(link: &str) -> bool {
    Url::parse(link).is_ok_and(|url| {
        url.scheme() == "https"
            && url.username().is_empty()
            && url.password().is_none_or(str::is_empty)
            && url.host_str().is_some_and(|host| DRIVE.contains(&host))
    })
}

/// `POST /wellbeing/cases/{case_id}/attachments`: `{ label?, url }`.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(CaseInPath { case_id }): Path<CaseInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;

    let transaction = db.begin().await?;
    locked(&transaction, &cell, &case_id).await?;
    let count = search!(Entity => CaseId eq case_id.as_str())
        .into_select()
        .count(&transaction)
        .await?;
    if count >= MOST_DOCUMENTS {
        let why = tf(
            "api.wellbeing_documents_full",
            &[&MOST_DOCUMENTS.to_string()],
        );
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let link = cut_text(text(sent.get("url")), LONGEST_LINK);
    if !is_drive_link(link) {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.wellbeing_document_link_refused",
        ));
    }
    let label = cut_text(text(sent.get("label")), LONGEST_LABEL);
    // Kept in the case, whatever the language of who reads it: in French, as the bot does.
    let unnamed = Lang::from("fr").get("api.wellbeing_document_unnamed");
    let label = if label.is_empty() { &*unnamed } else { label };
    let sealed_with = context(&case_id);
    let document = ActiveModel {
        case_id: Set(case_id.clone()),
        label: Set(sealed(label, &sealed_with)?),
        url: Set(sealed(link, &sealed_with)?),
        added_by_id: Set(cell.user_id().to_owned()),
        added_by_name: Set(cell.user_name().to_owned()),
        ..Default::default()
    };
    document.insert(&transaction).await?;
    mark_case_active(&transaction, &case_id).await?;
    add_events(&transaction, &cell, &case_id, &[("ATTACHMENT_ADDED", None)]).await?;
    transaction.commit().await?;

    cell.tell_case_change(db, "complété d'un document", Vec::new());
    case_answer(db, &case_id, StatusCode::CREATED, None).await
}

/// `DELETE /wellbeing/cases/{case_id}/attachments/{attachment_id}`: the file stays in
/// Drive.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(DocumentInPath {
        case_id,
        attachment_id,
    }): Path<DocumentInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;
    let no_document = || refused(StatusCode::NOT_FOUND, "api.wellbeing_document_not_found");

    let transaction = db.begin().await?;
    // A case they may not know of has no document either.
    let known = locked(&transaction, &cell, &case_id).await;
    known.map_err(|failure| match failure {
        Failure::Refused(..) => no_document(),
        failure => failure,
    })?;
    let removed = Entity::delete_many()
        .filter(Column::Id.eq(attachment_id))
        .filter(Column::CaseId.eq(case_id.as_str()))
        .exec(&transaction)
        .await?;
    if removed.rows_affected == 0 {
        return Err(no_document());
    }
    mark_case_active(&transaction, &case_id).await?;
    add_events(
        &transaction,
        &cell,
        &case_id,
        &[("ATTACHMENT_REMOVED", None)],
    )
    .await?;
    transaction.commit().await?;

    cell.tell_case_change(db, "modifié", Vec::new());
    case_answer(db, &case_id, StatusCode::OK, None).await
}
