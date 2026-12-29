//! What the staff does to the points of the members: `POST /reputation/adjustments`,
//! `POST /reputation/reset` and `DELETE /reputation/votes/{vote_id}`.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
    utils::aliases::ADb,
};

use super::{PICTURE, REPUTATION, tier_roles};
use base_bot::told::live_updates::{self, tell_pages};
use base_discord_people::identities;
use base_scheduling::background::run_in_background;
use base_web::{request::JsonBody, response::Failure};
use base_writing::{format::is_discord_id, sent_values::text};
use entities_progression::reputation_vote::{ActiveModel, Column, Entity, ReputationVoteKind};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    journal,
    network::data_server,
};
use guild_progression::member_gains::{self, Gains};

const JOURNAL: &str = "Réputation";
/// The points given or taken in one go.
const MOST_POINTS: i64 = 1000;
const LONGEST_REASON: usize = 200;

fn bad_request(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

/// Refuses a server where the module is off and anyone but an administrator. Gives the
/// server whose data this one uses.
async fn enter(db: &ADb, member: &InGuild) -> Result<String, Failure> {
    Sections::of(db, member, REPUTATION).await?;
    if !member.access.can_manage_settings() {
        return Err(sections::admins_only());
    }
    Ok(data_server(db, &member.guild_id).await)
}

/// The member the page names.
fn member_in(sent: &Value) -> Result<&str, Failure> {
    let user_id = sent["userId"].as_str().filter(|id| is_discord_id(id));
    user_id.ok_or_else(|| bad_request(&t("api.member_identifier_invalid")))
}

async fn points_of(db: &ADb, data_id: &str, user_id: &str) -> Result<i64, DbErr> {
    let points: Option<Option<i64>> = search!(Entity => GuildId eq data_id, ReceiverId eq user_id)
        .into_select()
        .select_only()
        .column_as(Column::Value.sum(), "points")
        .into_tuple()
        .one(db)
        .await?;
    Ok(points.flatten().unwrap_or_default())
}

/// Each of `user_ids` as the journal names them: « name (identifier) », the identifier
/// alone for who left. The page of a member finds its entries by the identifier.
async fn named<const N: usize>(db: &ADb, guild_id: &str, user_ids: [&str; N]) -> [String; N] {
    let asked = identities::once_each(user_ids);
    let known = match identities::of_members(db, guild_id, &asked, PICTURE).await {
        Ok(known) => known,
        Err(error) => {
            tracing::warn!(%error, "noms des membres non lus pour le journal");
            HashMap::default()
        }
    };
    user_ids.map(|user_id| {
        let (name, _) = identities::name_and_picture(&known, user_id);
        name.map_or_else(|| user_id.to_string(), |name| format!("{name} ({user_id})"))
    })
}

/// `POST /reputation/adjustments`: points given to a member, or taken. Written as a
/// thanks of another kind: the totals count it, the limit of the day doesn't.
pub async fn adjust(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let data_id = enter(db, &member).await?;
    let user_id = member_in(&sent)?;
    let points = whole(&sent["amount"])
        .filter(|points| *points != 0 && points.abs() <= MOST_POINTS)
        .and_then(|points| i32::try_from(points).ok())
        .ok_or_else(|| {
            let why = tf(
                "api.reputation_points_invalid",
                &[-MOST_POINTS, MOST_POINTS],
            );
            bad_request(&why)
        })?;
    if !matches!(sent["reason"], Value::Null | Value::String(_)) {
        return Err(bad_request(&t("api.reputation_reason_invalid")));
    }
    let reason = Some(text(sent.get("reason"))).filter(|reason| !reason.is_empty());
    // As JavaScript counts.
    if reason.is_some_and(|reason| reason.encode_utf16().count() > LONGEST_REASON) {
        let why = tf("api.reputation_reason_too_long", &[LONGEST_REASON]);
        return Err(bad_request(&why));
    }

    let before = points_of(db, &data_id, user_id).await?;
    let after = before + i64::from(points);
    if after < 0 {
        let why = tf("api.reputation_below_zero", &[before]);
        let said = json!({ "error": why, "total": before });
        return Err(Failure::Refused(StatusCode::CONFLICT, said));
    }
    ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id.clone()),
        giver_id: Set(member.session.user_id.clone()),
        receiver_id: Set(user_id.to_string()),
        kind: Set(ReputationVoteKind::Adjustment),
        value: Set(points),
        reason: Set(reason.map(str::to_string)),
        ..Default::default()
    }
    .insert(db)
    .await?;
    tell_pages(guild_id, live_updates::REPUTATION);
    let tiers = tier_roles::tiers_of(db, &data_id).await?;
    tier_roles::follow(db, guild_id, &tiers, user_id, (before, after)).await;

    let [name] = named(db, guild_id, [user_id]).await;
    let why = reason.map_or_else(String::new, |reason| format!(", motif : {reason}"));
    let details = format!("{points:+} point(s) pour {name} ({before} → {after}){why}.");
    journal::note_by_hand(db, &member, JOURNAL, "Ajustement de réputation", &details).await;
    Ok(Json(json!({ "before": before, "after": after })).into_response())
}

/// A whole number sent as a number, `2.0` included.
fn whole(sent: &Value) -> Option<i64> {
    let number = sent.as_f64()?;
    (number.fract() == 0.0 && number.abs() < 1e9).then_some(number as i64)
}

/// `POST /reputation/reset`: `{ scope: "member", userId }` or `{ scope: "guild" }`. What
/// the points already earned stays.
pub async fn reset(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let data_id = enter(&engine.db, &member).await?;
    match sent["scope"].as_str() {
        Some("member") => reset_member(&engine.db, &member, &data_id, member_in(&sent)?).await,
        Some("guild") => reset_server(&engine, &member, &data_id).await,
        _ => Err(bad_request(&t("api.reputation_reset_scope_invalid"))),
    }
}

/// The points the member received; the thanks they gave stay.
async fn reset_member(
    db: &ADb,
    member: &InGuild,
    data_id: &str,
    user_id: &str,
) -> Result<Response, Failure> {
    let guild_id = member.guild_id.as_str();
    let removed = Entity::delete_many()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::ReceiverId.eq(user_id))
        .exec(db)
        .await?
        .rows_affected;
    tell_pages(guild_id, live_updates::REPUTATION);
    let tiers = tier_roles::tiers_of(db, data_id).await?;
    tier_roles::follow(db, guild_id, &tiers, user_id, (0, 0)).await;

    let [name] = named(db, guild_id, [user_id]).await;
    let details = format!("Réputation de {name} remise à zéro ({removed} ligne(s) retirée(s)).");
    let action = "Remise à zéro de la réputation d'un membre";
    journal::note_by_hand(db, member, JOURNAL, action, &details).await;
    Ok(Json(json!({ "removed": removed })).into_response())
}

/// Every point of the server. The roles are taken back aside: the page doesn't wait for
/// Discord, one member after the other.
async fn reset_server(
    engine: &AEngine,
    member: &InGuild,
    data_id: &str,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.clone();
    let receivers: Vec<String> = search!(Entity => GuildId eq data_id)
        .into_select()
        .select_only()
        .column(Column::ReceiverId)
        .distinct()
        .into_tuple()
        .all(db)
        .await?;
    let receivers: HashSet<String> = receivers.into_iter().collect();
    let members = receivers.len();
    let lines = Entity::delete_many()
        .filter(Column::GuildId.eq(data_id))
        .exec(db)
        .await?
        .rows_affected;
    tell_pages(&guild_id, live_updates::REPUTATION);
    let tiers = tier_roles::tiers_of(db, data_id).await?;

    let details = format!(
        "Toute la réputation du serveur remise à zéro : {lines} ligne(s), {members} membre(s)."
    );
    let action = "Remise à zéro de la réputation du serveur";
    journal::note_by_hand(db, member, JOURNAL, action, &details).await;
    let engine = engine.clone();
    run_in_background("rôles de palier après une remise à zéro", async move {
        tier_roles::take_all(&engine.db, &guild_id, &tiers, &receivers).await
    });
    Ok(Json(json!({ "removed": lines, "members": members })).into_response())
}

#[derive(Deserialize)]
pub struct VoteInPath {
    vote_id: String,
}

/// `DELETE /reputation/votes/{vote_id}`: a thanks that was abused, or points the staff
/// takes back. What it earned goes, and the roles with it.
pub async fn remove_vote(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(VoteInPath { vote_id }): Path<VoteInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let data_id = enter(db, &member).await?;
    let missing = || Failure::refused(StatusCode::NOT_FOUND, &t("api.reputation_vote_missing"));
    let vote = search!(Entity => Id eq vote_id.as_str(), GuildId eq data_id.as_str())
        .first(db)
        .await?
        .ok_or_else(missing)?;
    // Removed twice at once, its gains are taken back once.
    let removed = Entity::delete_by_id(vote_id.as_str()).exec(db).await?;
    if removed.rows_affected == 0 {
        return Err(missing());
    }
    tell_pages(guild_id, live_updates::REPUTATION);

    let receiver = vote.receiver_id.as_str();
    let earned = Gains {
        xp: i64::from(vote.xp_granted),
        coins: i64::from(vote.coins_granted),
    };
    member_gains::take_back(&engine, guild_id, receiver, earned).await;
    let after = points_of(db, &data_id, receiver).await?;
    let before = after + i64::from(vote.value);
    // Taken back, a withdrawal gives points: the total was lower.
    let tiers = tier_roles::tiers_of(db, &data_id).await?;
    tier_roles::follow(db, guild_id, &tiers, receiver, (before, after)).await;

    let [giver, receiver] = named(db, guild_id, [&vote.giver_id, receiver]).await;
    let details = if vote.kind == ReputationVoteKind::Adjustment {
        format!(
            "Ajustement de {} point(s) pour {receiver} retiré.",
            vote.value
        )
    } else {
        format!("Vote de {giver} pour {receiver} retiré.")
    };
    let action = "Retrait d'un vote de réputation";
    journal::note_by_hand(db, &member, JOURNAL, action, &details).await;
    Ok(Json(json!({ "deleted": true })).into_response())
}
