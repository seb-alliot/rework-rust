//! `GET /api/dashboard/guilds/{guild_id}/exports/progression`: the level, the
//! coins and the quests of every member, for the file the page offers.
use runique::prelude::*;

use base_web::response::Failure;
use entities_games::{rpg_profile as player, rpg_quest_progress as quest};
use entities_progression::member_level as level;
use entities_servers::member_profile as profile;
use guild_core::{
    access::InGuild,
    network::{data_server, data_server_of},
};

#[derive(Default)]
struct Progress {
    level: i32,
    xp: i32,
    coins: i32,
    rpg_level: i32,
    rpg_xp: i32,
    daily_streak: i32,
    rpg_quests: i64,
}

#[derive(Serialize)]
pub struct MembersAnswer {
    pub members: Vec<ListedMember>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedMember {
    pub username: String,
    pub user_id: String,
    pub level: i32,
    pub xp: i32,
    pub coins: i32,
    pub rpg_level: i32,
    pub rpg_xp: i32,
    pub daily_streak: i32,
    pub quests_completed: i32,
    pub rpg_quests_completed: i64,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let read = Read::of_server(&engine.db, &member.guild_id).await?;
    let members = read.members();
    Ok(Json(MembersAnswer { members }).into_response())
}

/// A member, then the name shown on the server, the account's and its username.
type Names = (String, Option<String>, Option<String>, Option<String>);

/// What the database holds of the members of a server.
struct Read {
    /// The level and its XP.
    levels: Vec<(String, i32, i32)>,
    /// The coins, the level, the XP and the days in a row of the RPG.
    players: Vec<(String, i32, i32, i32, i32)>,
    /// How many quests were completed.
    quests: Vec<(String, i64)>,
    names: Vec<Names>,
}

impl Read {
    async fn of_server(db: &ADb, guild_id: &str) -> Result<Self, DbErr> {
        let data_id = data_server(db, guild_id).await;
        let level_data_id = data_server_of(db, guild_id, level::Entity).await;
        let game_data_id = data_server_of(db, guild_id, player::Entity).await;
        let game_data_id = game_data_id.as_str();
        let levels = search!(level::Entity => GuildId eq level_data_id)
            .into_select()
            .select_only()
            .columns([
                level::Column::UserId,
                level::Column::Level,
                level::Column::Xp,
            ])
            .into_tuple::<(String, i32, i32)>()
            .all(db);
        let players = search!(player::Entity => GuildId eq game_data_id)
            .into_select()
            .select_only()
            .columns([
                player::Column::UserId,
                player::Column::Balance,
                player::Column::Level,
                player::Column::Xp,
                player::Column::DailyStreak,
            ])
            .into_tuple::<(String, i32, i32, i32, i32)>()
            .all(db);
        let quests = quest::Entity::find()
            .select_only()
            .column(quest::Column::UserId)
            .column_as(quest::Column::Id.count(), "quests")
            .filter(quest::Column::GuildId.eq(game_data_id))
            .filter(quest::Column::Status.is_in(["COMPLETED", "CLAIMED"]))
            .group_by(quest::Column::UserId)
            .into_tuple::<(String, i64)>()
            .all(db);
        // Every name at once: asked by identifier, a large server would send tens
        // of thousands of them. Who left shows their identifier.
        let names = search!(profile::Entity => GuildId eq data_id, GuildLeftAt isnull)
            .into_select()
            .select_only()
            .columns([
                profile::Column::UserId,
                profile::Column::DisplayName,
                profile::Column::GlobalName,
                profile::Column::Username,
            ])
            .into_tuple::<Names>()
            .all(db);
        let (levels, players, quests, names) = tokio::try_join!(levels, players, quests, names)?;
        Ok(Self {
            levels,
            players,
            quests,
            names,
        })
    }

    /// The members with any progress, the most advanced first.
    fn members(self) -> Vec<ListedMember> {
        let mut names: HashMap<String, String> = self
            .names
            .into_iter()
            .filter_map(|(user_id, shown, global, account)| {
                let mut known = [shown, global, account].into_iter().flatten();
                Some((user_id, known.find(|name| !name.is_empty())?))
            })
            .collect();
        let mut progress: HashMap<String, Progress> = HashMap::with_capacity(self.levels.len());
        for (user_id, level, xp) in self.levels {
            let of_member = progress.entry(user_id).or_default();
            (of_member.level, of_member.xp) = (level, xp);
        }
        for (user_id, coins, level, xp, streak) in self.players {
            let of_member = progress.entry(user_id).or_default();
            of_member.coins = coins;
            (of_member.rpg_level, of_member.rpg_xp) = (level, xp);
            of_member.daily_streak = streak;
        }
        for (user_id, quests) in self.quests {
            progress.entry(user_id).or_default().rpg_quests = quests;
        }

        let mut members: Vec<(String, Progress)> = progress.into_iter().collect();
        members.sort_unstable_by(|(id, one), (other_id, other)| {
            (other.xp, other.coins)
                .cmp(&(one.xp, one.coins))
                .then_with(|| id.cmp(other_id))
        });
        members
            .into_iter()
            .map(|(user_id, of_member)| ListedMember {
                username: names.remove(&user_id).unwrap_or_else(|| user_id.clone()),
                user_id,
                level: of_member.level,
                xp: of_member.xp,
                coins: of_member.coins,
                rpg_level: of_member.rpg_level,
                rpg_xp: of_member.rpg_xp,
                daily_streak: of_member.daily_streak,
                quests_completed: 0,
                rpg_quests_completed: of_member.rpg_quests,
            })
            .collect()
    }
}
