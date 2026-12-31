//! The team of a member in the game: their clan, or their guild of the game,
//! as the server or the quest chose. A raid and a quest always give the same
//! answer.
use runique::prelude::*;

use crate::{
    characters::{self, GUILDS, TeamsInForce},
    clans::{
        ServerClans,
        member_points::{self, Award, clan_among},
        of_server,
    },
};
use base_database::{
    data_server::{data_server, data_server_of},
    server_part::ServerPart,
};
use base_discord::server_content::server;
use entities_games::{rpg_guild, rpg_profile as player};

/// The part of a reward everyone gets alike, in hundredths: the rest follows
/// what each did.
pub const USUAL_EQUAL_SHARE: i64 = 30;

pub struct Team {
    /// The identifier of the clan or of the guild.
    pub key: String,
    pub name: String,
}

/// The team of the member when teams are made of `mode`; the clans unless it is
/// `RPG_GUILD`. `None` for who has none.
pub async fn of_member(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    mode: &str,
) -> Result<Option<Team>, DbErr> {
    if mode == GUILDS {
        let data_id = data_server_of(db, guild_id, player::Entity).await;
        let Some(id) = guild_of(db, &data_id, user_id).await? else {
            return Ok(None);
        };
        let known: Option<(String, String)> = rpg_guild::Entity::find_by_id(id)
            .select_only()
            .columns([rpg_guild::Column::Id, rpg_guild::Column::Name])
            .into_tuple()
            .one(db)
            .await?;
        return Ok(known.map(|(key, name)| Team { key, name }));
    }
    let member = match server::member(guild_id, user_id).await {
        Ok(member) => member,
        Err(error) => {
            tracing::warn!(%error, guild_id, user_id, "membre illisible, équipe inconnue");
            return Ok(None);
        }
    };
    let Some(member) = member.as_ref() else {
        return Ok(None);
    };
    let data_id = data_server(db, guild_id).await;
    let clans = of_server(db, &data_id).await?;
    Ok(clan_among(&clans, member).map(|clan| Team {
        key: clan.id.clone(),
        name: clan.name.clone(),
    }))
}

async fn guild_of(db: &ADb, data_id: &str, user_id: &str) -> Result<Option<String>, DbErr> {
    let guild: Option<Option<String>> =
        search!(player::Entity => GuildId eq data_id, UserId eq user_id)
            .into_select()
            .select_only()
            .column(player::Column::RpgGuildId)
            .into_tuple()
            .one(db)
            .await?;
    Ok(guild.flatten())
}

/// Whether [`award`] has a team to give the points of the member to: asked before they pay
/// for some.
pub async fn may_receive(db: &ADb, guild_id: &str, user_id: &str) -> Result<bool, DbErr> {
    let teams = TeamsInForce::read(db, guild_id).await?;
    if teams.are_guilds {
        let guild = of_member(db, guild_id, user_id, GUILDS).await?;
        return Ok(teams.guilds_opened && guild.is_some());
    }
    let settings = ServerClans::of_server(db, guild_id).await?;
    if !settings.is_some_and(|settings| settings.clans_enabled && settings.clan_points_from_rpg) {
        return Ok(false);
    }
    // Any mode but the guilds is the clans.
    Ok(of_member(db, guild_id, user_id, "CLAN").await?.is_some())
}

/// What a member's own action brought to their team.
#[derive(Clone, Copy, Default)]
pub struct Brought {
    pub amount: i64,
    /// To their guild of the game, as experience; to their clan otherwise.
    pub is_to_guild: bool,
}

/// Gives the team of the member the points of something they did alone: a
/// monster beaten, a quest of their own. What a team did together is paid to
/// the team that did it instead. The action is already paid: a failure is only
/// logged.
pub async fn award(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
    amount: i64,
    from: &'static str,
) -> Brought {
    if amount <= 0 {
        return Brought::default();
    }
    match try_to_award(engine, guild_id, user_id, amount, from).await {
        Ok(brought) => brought,
        Err(error) => {
            tracing::error!(%error, guild_id, user_id, "points d'équipe non versés");
            Brought::default()
        }
    }
}

async fn try_to_award(
    engine: &AEngine,
    guild_id: &str,
    user_id: &str,
    amount: i64,
    from: &'static str,
) -> Result<Brought, DbErr> {
    let db = &engine.db;
    let teams = TeamsInForce::read(db, guild_id).await?;
    if teams.are_guilds {
        if !teams.guilds_opened {
            return Ok(Brought::default());
        }
        let data_id = data_server_of(db, guild_id, player::Entity).await;
        let Some(guild) = guild_of(db, &data_id, user_id).await? else {
            return Ok(Brought::default());
        };
        let given = characters::give_to_guild(db, &guild, amount).await?;
        return Ok(given.map_or_else(Brought::default, |_| Brought {
            amount,
            is_to_guild: true,
        }));
    }
    let settings = ServerClans::of_server(db, guild_id).await?;
    if !settings.is_some_and(|settings| settings.clans_enabled && settings.clan_points_from_rpg) {
        return Ok(Brought::default());
    }
    let award = Award {
        user_id: user_id.to_string(),
        amount,
    };
    let granted = member_points::award(engine, guild_id, from, &[award], None).await?;
    Ok(Brought {
        amount: granted.get(user_id).copied().unwrap_or(0),
        is_to_guild: false,
    })
}

/// What a team did together, and the points its members are owed for it. They go to the team
/// that did it, whatever the one of each member is by now.
pub trait PaidTogether: Sync {
    /// Where the points come from, among `contributions::source`.
    const SOURCE: &'static str;

    /// What teams are made of: clans, unless it is `RPG_GUILD`.
    fn mode(&self) -> &str;

    fn team_key(&self) -> &str;

    fn awards(&self) -> Vec<Award>;

    /// Gives the points, and says what each member really brought.
    fn give_points(
        &self,
        engine: &AEngine,
        guild_id: &str,
    ) -> impl Future<Output = Result<HashMap<String, i64>, DbErr>> + Send {
        async move {
            let (db, awards) = (&engine.db, self.awards());
            if self.mode() == GUILDS {
                let whole: i64 = Iterator::sum(awards.iter().map(|award| award.amount));
                let given = characters::give_to_guild(db, self.team_key(), whole).await?;
                let brought = awards.into_iter().filter(|_| given.is_some());
                return Ok(brought.map(|award| (award.user_id, award.amount)).collect());
            }
            let settings = ServerClans::of_server(db, guild_id).await?;
            let is_open = settings
                .is_some_and(|settings| settings.clans_enabled && settings.clan_points_from_rpg);
            if !is_open {
                return Ok(HashMap::new());
            }
            member_points::award(engine, guild_id, Self::SOURCE, &awards, None).await
        }
    }
}

/// Shares `whole` between those who did `done`, in the same order:
/// `equal_share` hundredths of it alike, the rest in proportion to what each
/// did. What the roundings leave is given to no one.
pub fn shared(done: &[i64], whole: i64, equal_share: i64) -> Vec<i64> {
    if done.is_empty() || whole <= 0 {
        return vec![0; done.len()];
    }
    let count = i64::try_from(done.len()).unwrap_or(i64::MAX);
    let alike = whole * equal_share.clamp(0, 100) / 100 / count;
    let rest = whole - alike * count;
    let done: Vec<i64> = done.iter().map(|done| Ord::max(0, *done)).collect();
    let total: i64 = done.iter().sum();
    done.iter()
        .map(|done| {
            let in_proportion = if total > 0 {
                i128::from(rest) * i128::from(*done) / i128::from(total)
            } else {
                0
            };
            alike + i64::try_from(in_proportion).unwrap_or(0)
        })
        .collect()
}
