//! The inbox of the dashboard, where the staff reads its notifications.
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::ExprTrait;

use super::sending::Notice;
use base_database::db::now;
use entities_settings::notification::{ActiveModel, Column, Entity};

/// Writes `notice`, in place of the unread one of the same `group_key` if any.
pub(crate) async fn write(
    db: &ADb,
    notice: &Notice<'_>,
    group_key: Option<&str>,
) -> Result<(), DbErr> {
    let written = ActiveModel {
        title: Set(notice.title.to_string()),
        message: Set(notice.message.to_string()),
        notification_type: Set(notice.severity.name().to_string()),
        link: Set(notice.link.map(str::to_string)),
        actor_id: Set(notice.actor_id.map(str::to_string)),
        data: Set(notice.data.clone()),
        updated_at: Set(now()),
        ..Default::default()
    };
    if let Some(group_key) = group_key {
        let unread = search!(Entity =>
            GuildId eq notice.guild_id, UserId eq notice.user_id, GroupKey eq group_key,
            IsRead eq false, ArchivedAt isnull)
        .into_select()
        .select_only()
        .column(Column::Id)
        .into_tuple::<String>()
        .one(db)
        .await?;
        if let Some(unread) = unread {
            Entity::update_many()
                .set(written)
                .col_expr(Column::Count, Expr::col(Column::Count).add(1))
                .filter(Column::Id.eq(unread))
                .exec(db)
                .await?;
            return Ok(());
        }
    }
    ActiveModel {
        guild_id: Set(notice.guild_id.to_string()),
        user_id: Set(notice.user_id.to_string()),
        kind: Set(notice.kind.name.to_string()),
        category: Set(notice.kind.category.to_string()),
        group_key: Set(group_key.map(str::to_string)),
        ..written
    }
    .insert(db)
    .await?;
    Ok(())
}
