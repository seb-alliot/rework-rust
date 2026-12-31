//! Two accounts of one member are in the same clan.
// Bot: clanService.ts, `syncMemberClanFromDcLink`.
use runique::prelude::*;

use super::Rules;
use base_database::server_part::ServerPart;
use base_discord::{
    members::roles,
    server_content::server::{Member, ask_member},
};
use base_web::response::Failure;
use entities_progression::member_level;
use guild_core::{language::spoken_on, network::data_server};
use guild_progression::clans::{
    KnownClan, clan_change::move_points, member_points::clan_among, of_server,
};

/// Gives both accounts the same clan: the one either has, that of the account with the
/// most experience when they have two. Nothing when one isn't on the server.
pub async fn align(db: &ADb, guild_id: &str, first: &str, second: &str) -> Result<(), Failure> {
    let rules = Rules::of_server(db, guild_id).await?;
    let Some(rules) = rules.filter(|rules| rules.clans_enabled) else {
        return Ok(());
    };
    let data_id = data_server(db, guild_id).await;
    let clans = of_server(db, &data_id).await?;
    if clans.is_empty() {
        return Ok(());
    }
    let (one, other) = tokio::try_join!(ask_member(guild_id, first), ask_member(guild_id, second))?;
    let (Some(one), Some(other)) = (one, other) else {
        return Ok(());
    };
    let aligning = Aligning {
        db,
        guild_id,
        data_id: &data_id,
        season: rules.current_clan_season,
    };
    match (clan_among(&clans, &one), clan_among(&clans, &other)) {
        (Some(clan), None) => aligning.give(&other, clan, &one).await,
        (None, Some(clan)) => aligning.give(&one, clan, &other).await,
        (Some(of_one), Some(of_other)) if of_one.id != of_other.id => {
            let experience = experience_of(db, &data_id, [first, second]).await?;
            let of = |user_id: &str| experience.get(user_id).copied().unwrap_or(0);
            if of(first) >= of(second) {
                aligning.change(&other, of_other, of_one, &one).await
            } else {
                aligning.change(&one, of_one, of_other, &other).await
            }
        }
        _ => Ok(()),
    }
}

async fn experience_of(
    db: &ADb,
    data_id: &str,
    user_ids: [&str; 2],
) -> Result<HashMap<String, i32>, DbErr> {
    let levels: Vec<(String, i32)> =
        search!(member_level::Entity => GuildId eq data_id, UserId in (user_ids))
            .into_select()
            .select_only()
            .columns([member_level::Column::UserId, member_level::Column::Xp])
            .into_tuple()
            .all(db)
            .await?;
    Ok(levels.into_iter().collect())
}

struct Aligning<'a> {
    db: &'a ADb,
    guild_id: &'a str,
    data_id: &'a str,
    season: i32,
}

impl Aligning<'_> {
    /// `like`: the account theirs is aligned on.
    async fn give(&self, member: &Member, clan: &KnownClan, like: &Member) -> Result<(), Failure> {
        let reason = self.reason(like).await;
        roles::give(self.guild_id, member.id(), &clan.role_id, &reason).await?;
        Ok(())
    }

    /// Refused, the member stays in their clan: never in two, nor in none.
    async fn change(
        &self,
        member: &Member,
        from: &KnownClan,
        to: &KnownClan,
        like: &Member,
    ) -> Result<(), Failure> {
        let reason = self.reason(like).await;
        let (given, taken) = ([to.role_id.as_str()], [from.role_id.as_str()]);
        roles::give_and_take(self.guild_id, member.id(), &given, &taken, &reason).await?;
        // The points of a member are under one of their accounts only, either of them.
        let accounts = [member.id(), like.id()];
        move_points(
            self.db,
            self.data_id,
            &accounts,
            &from.id,
            &to.id,
            self.season,
        )
        .await?;
        Ok(())
    }

    async fn reason(&self, like: &Member) -> String {
        let lang = spoken_on(self.db, self.guild_id).await;
        let reason = lang.get("bot.x3_clan_dual_account_reason");
        reason.replace("{tag}", &like.user.tag())
    }
}
