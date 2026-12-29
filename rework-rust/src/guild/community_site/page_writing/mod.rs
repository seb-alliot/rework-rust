//! The writes on a page of the site, under `/pages/{page_id}`, by those who may edit pages
//! of its kind.
mod changes;
mod publication;
mod restoring;

pub use changes::save;
pub use publication::{preview, schedule, unpublish};
pub use restoring::restore;

use runique::{
    prelude::{serde_json::json, *},
    sea_orm::{ActiveValue::Unchanged, TransactionTrait},
};

use super::{
    SiteMember,
    pages::{PageInPath, editable_page},
    public_copy,
};
use base_database::db::now;
use base_web::response::Failure;
use entities_websites::{community_site as site, site_page as page};

/// `DELETE /pages/{page_id}`: the pages under it go up one level.
pub async fn delete(
    Extension(engine): Extension<AEngine>,
    member: SiteMember,
    Path(PageInPath { page_id }): Path<PageInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let (site, found) = editable_page(db, &member, &page_id).await?;

    let transaction = db.begin().await?;
    page::Entity::update_many()
        .set(page::ActiveModel {
            parent_id: Set(found.parent_id),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(page::Column::ParentId.eq(page_id.as_str()))
        .exec(&transaction)
        .await?;
    if site.home_page_id.as_ref() == Some(&page_id) {
        let without_home = site::ActiveModel {
            id: Unchanged(site.id.clone()),
            home_page_id: Set(None),
            ..Default::default()
        };
        without_home.update(&transaction).await?;
    }
    page::Entity::delete_by_id(page_id)
        .exec(&transaction)
        .await?;
    transaction.commit().await?;

    public_copy::forget(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
