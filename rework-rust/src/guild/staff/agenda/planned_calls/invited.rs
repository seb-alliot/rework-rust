//! Who a call invites: lines of the staff, written for someone who has none yet.
// Bot: staffLeadershipService.ts, `resolveInviteeCUIDs`.
use runique::prelude::*;
use runique::sea_orm::Condition;

use base_database::db::now;
use base_writing::format::is_discord_id;
use entities_team::{staff_call_invitee as invitee, staff_member as staff};
use guild_core::network::data_server_of;
use guild_staff_file::on_server;

/// The grade of who enters the staff by an invitation.
const USUAL_GRADE: &str = "Staff";

/// The lines of the staff `named` points at, by their own identifier or by Discord
/// account; each once, in the same order.
pub(super) async fn lines_of(
    db: &ADb,
    guild_id: &str,
    named: &[&str],
) -> Result<Vec<staff::Model>, DbErr> {
    if named.is_empty() {
        return Ok(Vec::new());
    }
    let data_id = data_server_of(db, guild_id, staff::Entity).await;
    let pointed_at = Condition::any()
        .add(staff::Column::Id.is_in(named.iter().copied()))
        .add(staff::Column::UserId.is_in(named.iter().copied()));
    let mut known = search!(staff::Entity => GuildId eq data_id.as_str(), asc CreatedAt)
        .filter(pointed_at)
        .all(db)
        .await?;
    let is_known = |line: &staff::Model, name: &str| line.id == name || line.user_id == name;

    let mut arriving: Vec<staff::ActiveModel> = Vec::new();
    let mut asked = HashSet::new();
    for user_id in named.iter().copied() {
        if !is_discord_id(user_id)
            || known.iter().any(|line| is_known(line, user_id))
            || !asked.insert(user_id)
        {
            continue;
        }
        let who = match on_server(guild_id, user_id).await {
            Ok(who) => who.unwrap_or_default(),
            Err(error) => {
                tracing::warn!(%error, user_id, "invité d'un appel ajouté sans son nom");
                Default::default()
            }
        };
        arriving.push(staff::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(data_id.clone()),
            user_id: Set(user_id.to_string()),
            grade: Set(USUAL_GRADE.to_string()),
            username: Set(who.username),
            display_name: Set(who.display_name),
            avatar_url: Set(who.avatar_url),
            created_at: Set(now()),
            updated_at: Set(now()),
            ..Default::default()
        });
    }
    if !arriving.is_empty() {
        known.extend(
            staff::Entity::insert_many(arriving)
                .exec_with_returning(db)
                .await?,
        );
    }

    let mut lines: Vec<staff::Model> = Vec::new();
    for name in named {
        if let Some(place) = known.iter().position(|line| is_known(line, name)) {
            lines.push(known.remove(place));
        }
    }
    Ok(lines)
}

/// Writes who is invited to the call.
pub(super) async fn invite<C: ConnectionTrait>(
    db: &C,
    call_id: &str,
    invited: &[staff::Model],
) -> Result<Vec<invitee::Model>, DbErr> {
    if invited.is_empty() {
        return Ok(Vec::new());
    }
    let rows = invited.iter().map(|line| invitee::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        call_id: Set(call_id.to_string()),
        staff_user_id: Set(line.id.clone()),
        ..Default::default()
    });
    invitee::Entity::insert_many(rows)
        .exec_with_returning(db)
        .await
}
