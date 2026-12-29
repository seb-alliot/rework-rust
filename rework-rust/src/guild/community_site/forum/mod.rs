//! The forum of a site. A category belongs to the site alone, or mirrors a
//! forum channel of the server: what is written here then goes there through
//! the webhook of the category, under the name of the member, and the bot
//! copies here what is written there.
pub mod board;
mod drawn;
pub mod order;
pub mod removal;
pub mod solution;
pub mod staff_view;
mod webhook;
pub mod writing;

use runique::{prelude::*, utils::aliases::ADb};

use super::visitors::{Viewer, Visit};
use base_bot::told::after_write::tell_site;
use base_web::response::Failure;
use base_writing::format::is_row_id;
use entities_websites::{site_forum_category as category, site_forum_topic as topic};

/// Messages, or topics, on a page.
const PAGE_LENGTH: u64 = 25;

/// How many pages hold `count` lines, one for none.
fn pages_of(count: u64) -> u64 {
    Ord::max(1, count.div_ceil(PAGE_LENGTH))
}

/// How many topics each category has, and when someone last wrote in one.
async fn counts_of(
    db: &ADb,
    category_ids: &[&str],
) -> Result<HashMap<String, (i64, Option<NaiveDateTime>)>, DbErr> {
    let counts: Vec<(String, i64, Option<NaiveDateTime>)> = search!(topic::Entity =>
        CategoryId in (category_ids), DeletedAt isnull)
    .into_select()
    .select_only()
    .column(topic::Column::CategoryId)
    .column_as(topic::Column::Id.count(), "topics")
    .column_as(topic::Column::LastPostAt.max(), "last")
    .group_by(topic::Column::CategoryId)
    .into_tuple()
    .all(db)
    .await?;
    let counts = counts.into_iter();
    Ok(counts
        .map(|(id, topics, last)| (id, (topics, last)))
        .collect())
}

/// The category `id`, when it is one of the site.
async fn category_of(db: &ADb, site_id: &str, id: &str) -> Result<Option<category::Model>, DbErr> {
    if !is_row_id(id) {
        return Ok(None);
    }
    search!(category::Entity => Id eq id, SiteId eq site_id)
        .first(db)
        .await
}

/// The topic `id` with its category, when it is one of the site.
async fn topic_of(
    db: &ADb,
    site_id: &str,
    id: &str,
) -> Result<Option<(topic::Model, category::Model)>, DbErr> {
    if !is_row_id(id) {
        return Ok(None);
    }
    let Some(topic) = search!(topic::Entity => Id eq id, DeletedAt isnull)
        .first(db)
        .await?
    else {
        return Ok(None);
    };
    let category = category_of(db, site_id, &topic.category_id).await?;
    Ok(category.map(|category| (topic, category)))
}

impl Visit {
    async fn topic(&self, id: &str) -> Result<(topic::Model, category::Model), Failure> {
        topic_of(self.db(), &self.site.id, id)
            .await?
            .ok_or_else(|| self.not_found())
    }

    fn no_right(&self) -> Failure {
        self.refused(StatusCode::FORBIDDEN, "site_forum_err_forbidden")
    }

    /// Shows the change to those reading what `ids` name: a category, a topic.
    fn tell_readers(&self, ids: &[&str]) {
        for id in ids {
            tell_site(&self.site.guild_id, format!("forum:{id}"));
        }
    }
}

/// Whether the member may write in the category: the staff always may.
fn may_write(category: &category::Model, viewer: &Viewer) -> bool {
    let roles = category.write_role_ids.as_deref().unwrap_or_default();
    viewer.is_staff || roles.is_empty() || viewer.has_one_of(roles)
}
