//! What a card of the list tells of the moderation: the sanctions in force, the recent
//! warnings, and whether the staff left a note. By the rules of the signals of the sheet,
//! so that both say the same.
use runique::prelude::*;
use runique::sea_orm::Condition;
use sea_query::{Asterisk, Expr, Func};

use super::listed_members::ListedMember;
use crate::member_file::member_profile::{RECENT_WARNS, STILL_IN_FORCE};
use base_database::{
    data_server::{data_server, data_server_of},
    db::now,
};
use entities_sanctions::sanction::{self, SanctionStatus, SanctionType};
use entities_servers::member_profile as profile;

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Marks {
    active_sanctions: i64,
    recent_warns: i64,
    has_note: bool,
}

/// Adds `moderation` to the members who have something to tell. The list is shown without
/// them when they can't be read.
pub(super) async fn add_to(db: &ADb, guild_id: &str, members: &mut [ListedMember]) {
    if members.is_empty() {
        return;
    }
    let ids: Vec<&str> = members.iter().map(|member| member.id.as_str()).collect();
    let mut marks = match marks_of(db, guild_id, &ids).await {
        Ok(marks) => marks,
        Err(error) => {
            tracing::warn!(%error, "repères de modération des membres illisibles");
            return;
        }
    };
    for member in members {
        member.moderation = marks.remove(&member.id);
    }
}

async fn marks_of(db: &ADb, guild_id: &str, ids: &[&str]) -> Result<HashMap<String, Marks>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    let sanction_data_id = data_server_of(db, guild_id, sanction::Entity).await;
    let count = |of: Condition| Func::count(Expr::col(Asterisk)).filter(of);
    let active = Condition::all()
        .add(sanction::Column::Status.eq(SanctionStatus::Active))
        .add(sanction::Column::Kind.is_in(STILL_IN_FORCE));
    let warns = Condition::all()
        .add(sanction::Column::Kind.eq(SanctionType::Warn))
        .add(sanction::Column::CreatedAt.gte(now() - RECENT_WARNS));
    let counted = sanction::Entity::find()
        .select_only()
        .column(sanction::Column::TargetUserId)
        .expr_as(count(active), "active")
        .expr_as(count(warns), "warns")
        .filter(sanction::Column::GuildId.eq(sanction_data_id))
        .filter(sanction::Column::TargetUserId.is_in(ids.iter().copied()))
        .filter(sanction::Column::ArchivedAt.is_null())
        .group_by(sanction::Column::TargetUserId)
        .into_tuple::<(String, i64, i64)>()
        .all(db);
    let noted = search!(profile::Entity =>
        GuildId eq data_id, UserId in (ids), ModeratorNote not_null)
    .into_select()
    .select_only()
    .columns([profile::Column::UserId, profile::Column::ModeratorNote])
    .into_tuple::<(String, String)>()
    .all(db);
    let (counted, noted) = tokio::try_join!(counted, noted)?;
    let mut marks: HashMap<String, Marks> = HashMap::new();
    for (user_id, active_sanctions, recent_warns) in counted {
        if active_sanctions + recent_warns > 0 {
            let known = Marks {
                active_sanctions,
                recent_warns,
                has_note: false,
            };
            marks.insert(user_id, known);
        }
    }
    for (user_id, note) in noted {
        if !note.trim().is_empty() {
            marks.entry(user_id).or_default().has_note = true;
        }
    }
    Ok(marks)
}
