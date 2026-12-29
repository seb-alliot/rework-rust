//! Who brought the most to their clan in a season, and the role that says it.
use runique::{prelude::*, utils::aliases::ADb};

use crate::overview::points_of_clans;
use base_discord::{
    members::roles,
    server_content::server::{Member, ask_members},
};
use entities_community_life::{clan, clan_member_contribution as contribution};
use guild_progression::clans::WHOLE_CLAN;

/// Those a clan owes the most to; several when they tie.
pub struct Leaders {
    pub user_ids: Vec<String>,
    pub points: i64,
}

/// The clans with the points of a season, and who leads each.
pub struct Results {
    pub clans: Vec<clan::Model>,
    pub points: HashMap<String, i64>,
    /// By clan. None for a clan brought back to zero: the staff took its points
    /// away, and the lines of its members stayed.
    pub leaders: HashMap<String, Leaders>,
}

impl Results {
    pub async fn read(db: &ADb, data_id: &str, season: i32) -> Result<Self, DbErr> {
        let clans = search!(clan::Entity => GuildId eq data_id, asc CreatedAt).all(db);
        let lines = search!(contribution::Entity =>
            GuildId eq data_id, Season eq season, UserId ne WHOLE_CLAN, Xp gt 0,
            desc Xp, asc CreatedAt)
        .into_select()
        .select_only()
        .columns([
            contribution::Column::ClanId,
            contribution::Column::UserId,
            contribution::Column::Xp,
        ])
        .into_tuple::<(String, String, i32)>()
        .all(db);
        let (clans, lines, points) =
            tokio::try_join!(clans, lines, points_of_clans(db, data_id, season))?;
        let mut leaders: HashMap<String, Leaders> = HashMap::new();
        for (clan_id, user_id, xp) in lines {
            if points.get(&clan_id).is_none_or(|total| *total <= 0) {
                continue;
            }
            let first = leaders.entry(clan_id).or_insert_with(|| Leaders {
                user_ids: Vec::new(),
                points: i64::from(xp),
            });
            if first.points == i64::from(xp) {
                first.user_ids.push(user_id);
            }
        }
        Ok(Self {
            clans,
            points,
            leaders,
        })
    }

    fn total(&self, clan: &clan::Model) -> i64 {
        self.points.get(&clan.id).copied().unwrap_or(0)
    }

    /// The points of the first clan; zero when none has any.
    pub fn best(&self) -> i64 {
        let totals = self.clans.iter().map(|clan| self.total(clan));
        totals.fold(0, Ord::max)
    }

    /// The clans at the first place: several when they tie, none without points.
    pub fn winners(&self) -> Vec<&clan::Model> {
        let best = self.best();
        let clans = self.clans.iter();
        clans
            .filter(|clan| best > 0 && self.total(clan) == best)
            .collect()
    }
}

/// Takes the role of the leaders back from everyone who has it.
pub async fn take_back(guild_id: &str, clans: &[clan::Model], reason: &str) {
    let role_ids: Vec<&str> = clans
        .iter()
        .filter_map(|clan| clan.leader_role_id.as_deref())
        .collect();
    if role_ids.is_empty() {
        return;
    }
    let members: Vec<Member> = match ask_members(guild_id).await {
        Ok(members) => members,
        Err(error) => {
            tracing::warn!(%error, guild_id, "anciens chefs de clan non lus");
            return;
        }
    };
    for role_id in role_ids {
        for member in members.iter().filter(|member| member.has_role(role_id)) {
            if let Err(error) = roles::take(guild_id, member.id(), role_id, reason).await {
                let user_id = member.id();
                tracing::warn!(%error, guild_id, user_id, "rôle de chef de clan non retiré");
            }
        }
    }
}

/// Gives the role of the leaders; who left the server is passed over.
pub async fn give(guild_id: &str, role_id: &str, user_ids: &[String], reason: &str) {
    for user_id in user_ids {
        if let Err(error) = roles::give(guild_id, user_id, role_id, reason).await {
            tracing::warn!(%error, guild_id, user_id, "rôle de chef de clan non donné");
        }
    }
}
