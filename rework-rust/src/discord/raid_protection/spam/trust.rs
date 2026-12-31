//! How much a member is believed: for how long they have been there, how much they wrote, and
//! their roles.
// Bot: spam/index.ts, `buildTrustContext`.
use runique::{prelude::*, sea_orm::DerivePartialModel};

use base_database::data_server::data_server;
use base_writing::format::created_at_of_id;
use discord_automod::message_filters::{posted::Posted, short_memory::ShortMemory};
use entities_servers::{guild, member_profile as profile};
use guild_raid_protection::spam::judgement::Trust;

/// What a member wrote doesn't change fast enough to be asked at every message.
const FRESH_FOR: Duration = Duration::from_secs(300);

struct Known {
    message_count: i32,
    has_trusted_role: bool,
}

static KNOWN: LazyLock<ShortMemory<Known>> = LazyLock::new(|| ShortMemory::new(FRESH_FOR));

#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct TrustedRoles {
    moderator_role_id: Option<String>,
    base_staff_role_id: Option<String>,
    test_staff_role_id: Option<String>,
    regulation_role_id: Option<String>,
}

/// `now` in milliseconds.
pub async fn of_author(posted: &Posted<'_>, now: i64) -> Trust {
    let author = posted.author;
    let made_at = created_at_of_id(author.id());
    let member = posted.message.member.as_ref();
    let joined_at = member.and_then(|member| member.joined_at);
    let known = known_of(posted).await;
    let known = known
        .inspect_err(|error| {
            let user_id = author.id();
            tracing::warn!(%error, user_id, "ancienneté du membre illisible");
        })
        .ok();
    Trust {
        account_age: made_at.map(|made_at| now - made_at.and_utc().timestamp_millis()),
        member_for: joined_at.map(|joined_at| now - joined_at.as_micros() / 1000),
        message_count: known.as_ref().map_or(0, |known| known.message_count),
        has_role: author.role_ids().next().is_some(),
        has_trusted_role: known.is_some_and(|known| known.has_trusted_role),
    }
}

async fn known_of(posted: &Posted<'_>) -> Result<Arc<Known>, DbErr> {
    let (db, guild_id) = (&posted.engine.db, posted.guild_id);
    let user_id = posted.author.id();
    let name = format!("{guild_id}:{user_id}");
    if let Some(known) = KNOWN.recall(&name) {
        return Ok(known);
    }
    let data_id = data_server(db, guild_id).await;
    let count = search!(profile::Entity => GuildId eq data_id, UserId eq user_id)
        .into_select()
        .select_only()
        .column(profile::Column::MessageCount)
        .into_tuple::<i32>()
        .one(db);
    let roles = guild::Entity::find_by_id(guild_id)
        .into_partial_model::<TrustedRoles>()
        .one(db);
    let (count, roles) = tokio::try_join!(count, roles)?;
    let has_trusted_role = roles.is_some_and(|roles| {
        let roles = [
            roles.moderator_role_id,
            roles.base_staff_role_id,
            roles.test_staff_role_id,
            roles.regulation_role_id,
        ];
        roles.iter().flatten().any(|id| posted.author.has_role(id))
    });
    let known = Known {
        message_count: count.unwrap_or(0),
        has_trusted_role,
    };
    Ok(KNOWN.keep(&name, known))
}
