//! What a card of the list tells of the moderation: the sanctions in force, the recent
//! warnings, and whether the staff left a note. By the rules of the signals of the sheet,
//! so that both say the same.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};
use sea_orm::Condition;
use sea_query::{Asterisk, Expr, Func};

use crate::member_file::member_profile::{RECENT_WARNS, STILL_IN_FORCE};
use base_database::db::now;
use entities_sanctions::sanction::{self, SanctionStatus, SanctionType};
use entities_servers::member_profile as profile;

#[derive(Default)]
struct Marks {
    active_sanctions: i64,
    recent_warns: i64,
    has_note: bool,
}

/// Adds `moderation` to the members who have something to tell. The list is shown without
/// them when they can't be read.
pub(super) async fn add_to(db: &ADb, data_id: &str, members: &mut [Value]) {
    let ids = members.iter().filter_map(|each| each["id"].as_str());
    let ids: Vec<String> = ids.map(str::to_string).collect();
    if ids.is_empty() {
        return;
    }
    let marks = match marks_of(db, data_id, &ids).await {
        Ok(marks) => marks,
        Err(error) => {
            tracing::warn!(%error, "repères de modération des membres illisibles");
            return;
        }
    };
    for member in members {
        let known = member["id"].as_str().and_then(|id| marks.get(id));
        if let Some(known) = known {
            member["moderation"] = json!({
                "activeSanctions": known.active_sanctions,
                "recentWarns": known.recent_warns,
                "hasNote": known.has_note,
            });
        }
    }
}

async fn marks_of(
    db: &ADb,
    data_id: &str,
    ids: &[String],
) -> Result<HashMap<String, Marks>, DbErr> {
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
        .filter(sanction::Column::GuildId.eq(data_id))
        .filter(sanction::Column::TargetUserId.is_in(ids))
        .filter(sanction::Column::ArchivedAt.is_null())
        .group_by(sanction::Column::TargetUserId)
        .into_tuple::<(String, i64, i64)>()
        .all(db);
    let noted = profile::Entity::find()
        .select_only()
        .columns([profile::Column::UserId, profile::Column::ModeratorNote])
        .filter(profile::Column::GuildId.eq(data_id))
        .filter(profile::Column::UserId.is_in(ids))
        .filter(profile::Column::ModeratorNote.is_not_null())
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
