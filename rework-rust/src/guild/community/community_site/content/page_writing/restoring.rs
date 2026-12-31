//! `POST /pages/{page_id}/revisions/{revision_id}/restore`: a version published before is
//! the draft again. What the public reads waits for the next publication.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::ActiveValue::Unchanged,
};

use crate::{
    SiteMember,
    content::pages::{RevisionInPath, editable_page, kept_revision},
};
use base_bot::told::after_write::{SITE_PAGE_RESTORED, tell_bot_about};
use base_web::response::Failure;
use entities_websites::site_page::ActiveModel;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RestoredPage {
    id: String,
    title: String,
    draft_content: Value,
}

pub async fn restore(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    Path(RevisionInPath {
        page_id,
        revision_id,
    }): Path<RevisionInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let (site, _) = editable_page(db, &member, &page_id).await?;
    let revision = kept_revision(db, site, &page_id, &revision_id).await?;

    let restored = ActiveModel {
        id: Unchanged(page_id.clone()),
        draft_content: Set(revision.content),
        title: Set(revision.title),
        has_unpublished_changes: Set(true),
        last_edited_by_id: Set(Some(member.user_id)),
        collab_state: Set(None),
        ..Default::default()
    };
    let saved = restored.update(db).await?;
    // Those who are editing it start again from this draft.
    tell_bot_about(
        &member.guild_id,
        SITE_PAGE_RESTORED,
        json!({ "pageId": page_id }),
    );
    let page = RestoredPage {
        id: saved.id,
        title: saved.title,
        draft_content: saved.draft_content,
    };
    Ok(Json(json!({ "page": page })).into_response())
}
