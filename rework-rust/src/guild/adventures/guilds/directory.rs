//! The guilds of a server, seen by who is in none of them as well.
use runique::prelude::*;

use super::{capacity, member_counts, roster, village};
use entities_games::rpg_guild::{Entity, Model as Guild};
use guild_progression::players::Playing;
use guild_rpg::characters::village::Perks;

/// As many as a menu holds.
const MOST_LISTED: u64 = 25;

pub struct Listed {
    pub guild: Guild,
    pub members: i64,
}

impl Listed {
    pub fn is_full(&self) -> bool {
        self.members >= i64::from(capacity(self.guild.level))
    }
}

pub struct Directory {
    /// The strongest first.
    pub guilds: Vec<Listed>,
    /// All those of the server, listed or not.
    pub count: u64,
    /// The guild of who reads it.
    pub own_id: Option<String>,
}

pub async fn read(player: &impl Playing) -> Result<Directory, DbErr> {
    let (db, data_id) = (player.db(), player.data_id());
    let known = player.player().await?;
    let guilds = search!(Entity => GuildId eq data_id, desc Level, desc Xp)
        .limit(MOST_LISTED)
        .all(db);
    let count = search!(Entity => GuildId eq data_id).count(db);
    let (guilds, count, members) = tokio::try_join!(guilds, count, member_counts(db, data_id))?;
    let guilds = guilds.into_iter().map(|guild| Listed {
        members: members.get(&guild.id).copied().unwrap_or_default(),
        guild,
    });
    Ok(Directory {
        guilds: guilds.collect(),
        count,
        own_id: known.rpg_guild_id,
    })
}

/// What anybody may know of a guild; how much its treasury holds is for its members.
pub struct Sheet {
    pub listed: Listed,
    pub roster: Vec<(String, i32)>,
    /// How many buildings it has and what they give, `None` when the server closed the
    /// villages.
    pub village: Option<(usize, Perks)>,
    pub is_own: bool,
    pub may_join: bool,
}

/// `None` for a guild that is gone, or of another server.
pub async fn sheet(player: &impl Playing, guild_id: &str) -> Result<Option<Sheet>, DbErr> {
    let (db, data_id) = (player.db(), player.data_id());
    let guild = search!(Entity => Id eq guild_id, GuildId eq data_id)
        .first(db)
        .await?;
    let Some(guild) = guild else {
        return Ok(None);
    };
    let known = player.player().await?;
    let (roster, built) = tokio::try_join!(roster(db, guild_id), village::built_by(db, guild_id))?;
    let is_open = player.settings().village_enabled;
    let listed = Listed {
        guild,
        members: i64::try_from(roster.len()).unwrap_or(i64::MAX),
    };
    Ok(Some(Sheet {
        is_own: known.rpg_guild_id.as_deref() == Some(guild_id),
        may_join: known.rpg_guild_id.is_none() && !listed.is_full(),
        village: is_open.then(|| (built.len(), village::perks(player, &built))),
        listed,
        roster,
    }))
}

/// The guild of the player and its members, `None` for who has none.
pub async fn own(player: &impl Playing) -> Result<Option<(Guild, Vec<(String, i32)>)>, DbErr> {
    let known = player.player().await?;
    let Some(guild_id) = known.rpg_guild_id.as_deref() else {
        return Ok(None);
    };
    let db = player.db();
    let guild = Entity::find_by_id(guild_id).one(db);
    let (guild, roster) = tokio::try_join!(guild, roster(db, guild_id))?;
    Ok(guild.map(|guild| (guild, roster)))
}
