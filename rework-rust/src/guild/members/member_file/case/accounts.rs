//! The other accounts of the member, and the verifications asked of them.
use runique::sea_orm::Condition;
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
};

use super::About;
use base_discord::{DiscordError, requests::oauth};
use base_memory::discord_refusals;
use base_writing::format::{IsoDate, is_discord_id};
use entities_protection::security_verification as verification;
use entities_sanctions::linked_account::{Column, Entity, Model};
use entities_servers::member_profile as profile;
use entities_team::staff_member;
use guild_core::{
    access::InGuild,
    network::{data_server, data_server_of},
};
use guild_moderation::asked_verifications;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Linked {
    user_id: String,
    user_tag: String,
    avatar_url: Option<String>,
    #[serde(rename = "type")]
    kind: &'static str,
    status: &'static str,
}

/// The links between `user_id` and one of `others`, whichever end each is.
pub(super) fn between(user_id: &str, others: &[&str]) -> Condition {
    let tied = |own: Column, other: Column| {
        Condition::all()
            .add(own.eq(user_id))
            .add(other.is_in(others.iter().copied()))
    };
    Condition::any()
        .add(tied(Column::User1Id, Column::User2Id))
        .add(tied(Column::User2Id, Column::User1Id))
}

/// `accounts` without the member's own, each with the link that ties it to theirs.
pub(super) async fn linked(about: About<'_>, accounts: &[String]) -> Result<Vec<Linked>, DbErr> {
    let others = accounts.iter().map(String::as_str);
    let others: Vec<&str> = others.filter(|id| *id != about.user_id).collect();
    if others.is_empty() {
        return Ok(Vec::new());
    }
    let profiles = search!(profile::Entity =>
        GuildId eq about.data_id, UserId in (others))
    .all(about.db);
    let links = Entity::find()
        .filter(Column::GuildId.eq(about.data_id))
        .filter(between(about.user_id, &others))
        .all(about.db);
    let (profiles, links) = tokio::try_join!(profiles, links)?;
    let mut profiles: HashMap<String, profile::Model> = profiles
        .into_iter()
        .map(|profile| (profile.user_id.clone(), profile))
        .collect();
    let shown = others.into_iter().map(|id| {
        let is_theirs = |link: &&Model| link.user1_id == id || link.user2_id == id;
        // Linked through a third account, it has no link of its own with theirs.
        let link = links.iter().find(is_theirs);
        let (name, avatar_url) = profiles.remove(id).map_or((None, None), |known| {
            let name = known.display_name.or(known.user_tag).or(known.username);
            (name, known.avatar_url)
        });
        Linked {
            user_id: id.to_string(),
            user_tag: name.unwrap_or_else(|| tf("api.unnamed_user", &[id])),
            avatar_url,
            kind: link.map_or("DC", |link| link.kind.db_value()),
            status: link.map_or("UNKNOWN", |link| link.status.db_value()),
        }
    });
    Ok(shown.collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Verifications {
    entries: Vec<Verification>,
    total: u64,
    last_requested_at: Option<IsoDate>,
    last_verified_at: Option<IsoDate>,
    has_pending: bool,
    cooldown_until: Option<IsoDate>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Verification {
    id: String,
    status: &'static str,
    level: &'static str,
    requested_at: IsoDate,
    verified_at: Option<IsoDate>,
    expires_at: IsoDate,
}

pub(super) async fn verifications(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
) -> Result<Verifications, DbErr> {
    const SHOWN: u64 = 10;

    let asked = || search!(verification::Entity => GuildId eq guild_id, UserId eq user_id);
    let latest = asked()
        .order_by_desc(verification::Column::CreatedAt)
        .limit(SHOWN)
        .all(db);
    let (latest, total, recent) = tokio::try_join!(
        latest,
        asked().count(db),
        asked_verifications::recent(db, guild_id, user_id),
    )?;
    let entries: Vec<Verification> = latest
        .into_iter()
        .map(|entry| Verification {
            id: entry.id,
            status: entry.status.db_value(),
            level: entry.level.db_value(),
            requested_at: IsoDate(entry.created_at),
            verified_at: entry.verified_at.map(IsoDate),
            expires_at: IsoDate(entry.expires_at),
        })
        .collect();
    Ok(Verifications {
        total,
        last_requested_at: entries.first().map(|entry| entry.requested_at),
        last_verified_at: entries.iter().find_map(|entry| entry.verified_at),
        has_pending: recent.has_pending,
        cooldown_until: recent.cooldown_until.map(IsoDate),
        entries,
    })
}

/// The accounts linked to the Discord one, which Discord only tells the member
/// themselves, and why there are none.
pub(super) async fn connections(reader: &InGuild, user_id: &str) -> (Vec<Value>, String) {
    let nothing = |why: &str| (Vec::new(), t(why).into_owned());
    if reader.session.user_id != user_id {
        return nothing("api.connections_need_sign_in");
    }
    let Some(token) = reader.session.access_token() else {
        return nothing("api.connections_need_sign_in");
    };
    // A refused token isn't sent again at each page.
    let asked = format!("/users/@me/connections {user_id}");
    if discord_refusals::is_known(&asked) {
        return nothing("api.connections_unread");
    }
    let linked = match oauth::own_connections(&token).await {
        Ok(linked) => linked,
        Err(error) => {
            if let DiscordError::Refused(_) = error {
                discord_refusals::remember(asked);
            }
            tracing::warn!(%error, "connexions du compte non lues");
            return nothing("api.connections_unread");
        }
    };
    let shown = linked.as_array().into_iter().flatten().map(|account| {
        json!({
            "name": account["name"],
            "type": account["type"],
            "visible": account["visibility"] == 1,
        })
    });
    let note = t("api.connections_read").into_owned();
    (shown.collect(), note)
}

/// The account `sent` names: its identifier, as in a mention or not, or that of the row
/// of a member of the staff or of a profile.
pub(super) async fn account_of(
    db: &ADb,
    guild_id: &str,
    sent: &str,
) -> Result<Option<String>, DbErr> {
    let sent = sent.strip_prefix('!').unwrap_or(sent);
    if sent.bytes().all(|byte| byte.is_ascii_digit()) {
        return Ok(is_discord_id(sent).then(|| sent.to_string()));
    }
    let staff_data_id = data_server_of(db, guild_id, staff_member::Entity).await;
    let staff = search!(staff_member::Entity => GuildId eq staff_data_id, Id eq sent)
        .into_select()
        .select_only()
        .column(staff_member::Column::UserId)
        .into_tuple::<String>()
        .one(db)
        .await?;
    if staff.is_some() {
        return Ok(staff.filter(|id| is_discord_id(id)));
    }
    let data_id = data_server(db, guild_id).await;
    let known = search!(profile::Entity => GuildId eq data_id, Id eq sent)
        .into_select()
        .select_only()
        .column(profile::Column::UserId)
        .into_tuple::<String>()
        .one(db)
        .await?;
    Ok(known.filter(|id| is_discord_id(id)))
}
