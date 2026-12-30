//! Kicking those a link or a member brought, and forbidding a member to bring anyone.
// Bot: members.ts, `kickJoinedMembers` and its three callers.
use runique::sea_orm::{Condition, TransactionTrait};
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::invitation_links::{check_changes, link_of, refuse_wrong_code};
use base_database::{
    db::{create_or_change, now},
    whole_row::whole_row,
};
use base_discord::{
    members::sanctions::kick,
    rights::reach::outranks,
    server_content::server::{self, Member},
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{format::is_discord_id, sent_values::text};
use entities_measures::{
    guild_invite as link,
    member_invite::{Column, Entity},
    suspended_inviter as suspended,
};
use guild_core::{
    access::{InGuild, Own},
    journal,
};

/// What a purge did.
#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Purged {
    pub purged_count: usize,
    pub failed_count: usize,
}

impl Purged {
    /// As the journal says it.
    fn said(self) -> String {
        let failed = match self.failed_count {
            0 => String::new(),
            count => format!(", {count} échec(s)"),
        };
        format!("{} membre(s) exclu(s){failed}", self.purged_count)
    }

    fn answer(self) -> Response {
        let (purged, failed) = (self.purged_count, self.failed_count);
        let answer = json!({ "ok": true, "purgedCount": purged, "failedCount": failed });
        Json(answer).into_response()
    }
}

/// `POST /invitations/{code}/purge`
pub async fn send_link_purge(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path((_, code)): Path<(String, String)>,
) -> Result<Response, Failure> {
    Ok(purge_link(&engine, &member, &code).await?.answer())
}

/// Kicks those who came by the link `code`.
pub async fn purge_link(engine: &AEngine, member: &InGuild, code: &str) -> Result<Purged, Failure> {
    let db = &engine.db;
    check_changes(db, member).await?;
    refuse_wrong_code(code)?;
    link_of(db, &member.guild_id, code).await?;
    let reason = format!(
        "Purge de l'invitation {code} par {}",
        member.session.username
    );
    let purged = kick_those(engine, member, those(Column::InviteCode, code), &reason).await?;
    let details = format!("Purge de l'invitation {code} : {}.", purged.said());
    note(engine, member, "Purge invitation", &details).await;
    Ok(purged)
}

/// `POST /invitations/inviters/{user_id}/purge`
pub async fn send_inviter_purge(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path((_, user_id)): Path<(String, String)>,
) -> Result<Response, Failure> {
    Ok(purge_inviter(&engine, &member, &user_id).await?.answer())
}

/// Kicks those `inviter` brought, whatever the link.
pub async fn purge_inviter(
    engine: &AEngine,
    member: &InGuild,
    inviter: &str,
) -> Result<Purged, Failure> {
    check_changes(&engine.db, member).await?;
    refuse_wrong_account(inviter)?;
    let reason = format!(
        "Purge en cascade par créateur {inviter} par {}",
        member.session.username
    );
    let purged = kick_those(engine, member, those(Column::InviterId, inviter), &reason).await?;
    let details = format!("Membres invités par {inviter} purgés : {}.", purged.said());
    note(engine, member, "Purge en cascade par créateur", &details).await;
    Ok(purged)
}

/// `POST /invitations/suspended-inviters`: `{ userId, userTag?, reason?, cascade? }`.
pub async fn send_suspension(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let (suspended, cascade) = suspend_inviter(&engine, &member, &sent).await?;
    let answer = json!({
        "ok": true,
        "suspendedInviter": whole_row(&suspended),
        "cascade": cascade,
    });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

/// Forbids a member to bring anyone; with `cascade`, their links are suspended too and
/// those they brought are kicked.
pub async fn suspend_inviter(
    engine: &AEngine,
    member: &InGuild,
    sent: &Value,
) -> Result<(suspended::Model, Option<Purged>), Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    check_changes(db, member).await?;
    let user_id = text(sent.get("userId"));
    refuse_wrong_account(user_id)?;
    let written = |name: &str| Some(text(sent.get(name)).to_string()).filter(|s| !s.is_empty());
    let (tag, reason) = (written("userTag"), written("reason"));
    let is_cascade = sent["cascade"].as_bool().unwrap_or_default();

    let transaction = db.begin().await?;
    let row = suspended::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        user_id: Set(user_id.to_string()),
        user_tag: Set(tag.clone()),
        reason: Set(reason),
        updated_at: Set(now()),
        ..Default::default()
    };
    let key = [suspended::Column::GuildId, suspended::Column::UserId];
    let suspended = create_or_change(&transaction, row, &key).await?;
    if is_cascade {
        link::Entity::update_many()
            .col_expr(link::Column::IsSuspended, Expr::value(true))
            .col_expr(link::Column::UpdatedAt, Expr::value(now()))
            .filter(link::Column::GuildId.eq(guild_id))
            .filter(link::Column::InviterId.eq(user_id))
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;

    let details = format!(
        "Créateur suspendu : {user_id} ({}). Cascade : {}.",
        tag.as_deref().unwrap_or("sans tag"),
        if is_cascade { "Oui" } else { "Non" }
    );
    note(
        engine,
        member,
        "Suspension créateur d'invitations",
        &details,
    )
    .await;
    if !is_cascade {
        return Ok((suspended, None));
    }
    let reason = format!(
        "Purge cascade créateur suspendu {user_id} par {}",
        member.session.username
    );
    let purged = kick_those(engine, member, those(Column::InviterId, user_id), &reason).await?;
    Ok((suspended, Some(purged)))
}

fn refuse_wrong_account(user_id: &str) -> Result<(), Failure> {
    if is_discord_id(user_id) {
        return Ok(());
    }
    let why = t("api.member_identifier_invalid");
    Err(Failure::refused(StatusCode::BAD_REQUEST, &why))
}

fn those(column: Column, value: &str) -> Condition {
    Condition::all().add(column.eq(value))
}

/// Kicks one by one those still there among the arrivals `which`. The members as high as
/// who asks, themselves and the owner of the server are spared: they are neither counted
/// nor marked as gone, like those Discord keeps.
async fn kick_those(
    engine: &AEngine,
    asking: &InGuild,
    which: Condition,
    reason: &str,
) -> Result<Purged, Failure> {
    let (db, guild_id) = (&engine.db, asking.guild_id.as_str());
    let asking_id = asking.session.user_id.as_str();
    let known = server::server(guild_id).await?;
    let known = (*known).as_ref().ok_or_else(|| {
        let why = t("api.discord_server_not_found");
        Failure::refused(StatusCode::NOT_FOUND, &why)
    })?;
    let actor = server::ask_member(guild_id, asking_id).await?;
    // An administrator of the bot who isn't on the server has no role to compare.
    let is_spared = |target: &Member| match &actor {
        Some(actor) => !outranks(known, actor, target),
        None => known.is_owner(target) || target.id() == asking_id,
    };

    let arrivals: Vec<(String, String)> = Entity::find()
        .select_only()
        .columns([Column::Id, Column::UserId])
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::LeftAt.is_null())
        .filter(which)
        .into_tuple()
        .all(db)
        .await?;
    let mut purged = Purged::default();
    let mut gone = Vec::new();
    // The same person may have come several times without their departure being seen.
    let mut seen: HashMap<String, bool> = HashMap::new();
    for (arrival, user_id) in arrivals {
        if let Some(is_gone) = seen.get(&user_id) {
            if *is_gone {
                gone.push(arrival);
            }
            continue;
        }
        let is_gone = match server::ask_member(guild_id, &user_id).await {
            Ok(None) => true,
            Ok(Some(target)) if is_spared(&target) => false,
            Ok(Some(_)) => match kick(guild_id, &user_id, reason).await {
                Ok(()) => {
                    purged.purged_count += 1;
                    true
                }
                Err(error) => {
                    tracing::warn!(%error, guild_id, user_id, "membre invité non exclu");
                    purged.failed_count += 1;
                    false
                }
            },
            Err(error) => {
                tracing::warn!(%error, guild_id, user_id, "membre invité non lu");
                purged.failed_count += 1;
                false
            }
        };
        if is_gone {
            gone.push(arrival);
        }
        seen.insert(user_id, is_gone);
    }
    if !gone.is_empty() {
        Entity::update_many()
            .col_expr(Column::LeftAt, Expr::value(now()))
            .filter(Column::Id.is_in(gone))
            .exec(db)
            .await?;
    }
    Ok(purged)
}

async fn note(engine: &AEngine, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: "Invitations",
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(&engine.db, member, entry).await;
    forget_server_at_once(engine, &member.guild_id).await;
}
