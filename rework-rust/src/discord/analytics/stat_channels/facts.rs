//! What the statistics say of the last seven days, for the names that show it. These tables
//! belong to each server, even in a network.
use runique::{chrono::TimeDelta, prelude::*, translation::Lang};

use base_discord::{
    Refusal,
    server_content::{expressions, server},
};
use base_discord_people::identities;
use base_writing::format::grouped_number;
use discord_shared::checks::failures::Failed;
use entities_measures::{
    content_item_daily_stat as item, guild_daily_stat as day, member_daily_stat as member,
    member_invite as invite,
};
use guild_core::{network::data_server, placeholders::without_mass_mention};
use guild_stat_channels::words::Fact;

const UNKNOWN: &str = "-";
/// An emoji taken away stays in the statistics: the first of these still there is shown.
const EMOJIS_TRIED: u64 = 10;
/// Only their name is shown.
const AVATAR_SIZE: u16 = 64;

/// `-` for what can't be read, or when there is nothing.
pub async fn written(engine: &AEngine, guild_id: &str, fact: Fact, lang: Lang) -> String {
    let db = &engine.db;
    let read = match fact {
        Fact::Messages => messages(db, guild_id, lang).await.map(Some),
        Fact::Invited => invited(db, guild_id).await.map(Some),
        Fact::TopChatter => top_chatter(db, guild_id).await,
        Fact::TopInviter => top_inviter(db, guild_id).await,
        Fact::TopEmoji => top_emoji(db, guild_id).await,
    };
    let read = read.unwrap_or_else(|failure| {
        tracing::warn!(%failure, guild_id, "variable d'un salon compteur illisible");
        None
    });
    read.unwrap_or_else(|| UNKNOWN.to_string())
}

/// The key of the first of the last seven days, today included.
fn first_day() -> String {
    let day = Utc::now().date_naive() - TimeDelta::days(6);
    day.format("%Y-%m-%d").to_string()
}

async fn messages(db: &ADb, guild_id: &str, lang: Lang) -> Result<String, Failed> {
    let sent = search!(day::Entity => GuildId eq guild_id, DateKey gte first_day())
        .into_select()
        .select_only()
        .column_as(day::Column::MessagesCount.sum(), "sent")
        .into_tuple::<Option<i64>>()
        .one(db)
        .await?;
    Ok(grouped_number(sent.flatten().unwrap_or(0), lang.code()))
}

async fn invited(db: &ADb, guild_id: &str) -> Result<String, Failed> {
    let there = search!(invite::Entity =>
        GuildId eq guild_id, InviterId not_null, LeftAt isnull)
    .count(db)
    .await?;
    Ok(there.to_string())
}

async fn top_chatter(db: &ADb, guild_id: &str) -> Result<Option<String>, Failed> {
    let first = search!(member::Entity => GuildId eq guild_id, DateKey gte first_day())
        .into_select()
        .select_only()
        .column(member::Column::UserId)
        .group_by(member::Column::UserId)
        .order_by_desc(member::Column::MessagesCount.sum())
        .into_tuple::<String>()
        .one(db)
        .await?;
    match first {
        Some(user_id) => name_of(db, guild_id, &user_id).await,
        None => Ok(None),
    }
}

async fn top_inviter(db: &ADb, guild_id: &str) -> Result<Option<String>, Failed> {
    let first = search!(invite::Entity =>
        GuildId eq guild_id, InviterId not_null, LeftAt isnull)
    .into_select()
    .select_only()
    .column(invite::Column::InviterId)
    .group_by(invite::Column::InviterId)
    .order_by_desc(invite::Column::UserId.count())
    .into_tuple::<Option<String>>()
    .one(db)
    .await?;
    match first.flatten() {
        Some(user_id) => name_of(db, guild_id, &user_id).await,
        None => Ok(None),
    }
}

async fn top_emoji(db: &ADb, guild_id: &str) -> Result<Option<String>, Failed> {
    let kinds = ["emoji_guild", "reaction_guild"];
    let used = search!(item::Entity =>
        GuildId eq guild_id, DateKey gte first_day(), Kind in (kinds))
    .into_select()
    .select_only()
    .column(item::Column::Key)
    .group_by(item::Column::Key)
    .order_by_desc(item::Column::Count.sum())
    .limit(EMOJIS_TRIED)
    .into_tuple::<String>()
    .all(db)
    .await?;
    if used.is_empty() {
        return Ok(None);
    }
    let there = expressions::emojis(guild_id).await.map_err(Refusal::from)?;
    let first = used
        .iter()
        .find_map(|id| there.iter().find(|emoji| emoji.id == *id));
    Ok(first.map(|emoji| emoji.name.clone()))
}

/// The name they show on the server, else that of their account, even once they left.
async fn name_of(db: &ADb, guild_id: &str, user_id: &str) -> Result<Option<String>, Failed> {
    let asked = [user_id];
    let mut known = identities::of_members(db, guild_id, &asked, AVATAR_SIZE).await?;
    if let Some(who) = known.remove(user_id) {
        return Ok(Some(without_mass_mention(&who.name)));
    }
    let data_id = data_server(db, guild_id).await;
    let mut accounts = identities::account_names(db, guild_id, &data_id, &asked).await?;
    let name = match accounts.remove(user_id) {
        Some(name) => Some(name),
        None => {
            let account = server::ask_user(user_id).await.map_err(Refusal::from)?;
            account.map(|account| account.global_name.unwrap_or(account.username))
        }
    };
    Ok(name.map(|name| without_mass_mention(&name)))
}
