//! `/clan dedupe`: one clan for each member who has several. The bot keeps to one clan as
//! the roles are given, but doesn't go over those who already had two.
// Bot: clanService.ts, `runDeduplicate`.
use std::cmp::Reverse;

use runique::{
    prelude::*,
    translation::{t, tf},
};

use super::{Asker, Followed, MEMBER_PAUSE};
use crate::{one_clan::points_in_clans, record_change, seasons::SeasonState};
use base_database::server_part::ServerPart;
use base_discord::{
    members::roles,
    server_content::server::{Member, ask_members},
};
use base_scheduling::background::run_in_background;
use base_web::response::Failure;
use guild_core::language::spoken_on;
use guild_progression::clans::{KnownClan, accounts_of, clan_change::move_points, of_server};

struct Cleanup {
    db: ADb,
    guild_id: String,
    data_id: String,
    season: i32,
    clans: Vec<KnownClan>,
    /// How many members each clan has, in the order of `clans`.
    sizes: Vec<usize>,
    reason: String,
}

/// Starts the cleanup, and gives what to say of it.
pub async fn start(engine: &AEngine, asker: Asker) -> Result<String, Failure> {
    let db = &engine.db;
    let Asker {
        guild_id,
        data_id,
        who,
    } = asker;
    let mut task = Followed::start(engine, &guild_id, "dedupe").await?;

    let clans = of_server(db, &data_id).await?;
    if clans.len() < 2 {
        return Err(Failure::wrong("api.clan_dedupe_needs_two"));
    }
    let members = ask_members(&guild_id).await.map_err(|_| {
        let status = StatusCode::INTERNAL_SERVER_ERROR;
        Failure::because(status, "api.clan_members_unreadable")
    })?;
    let in_clan = |clan: &KnownClan| {
        let members = members
            .iter()
            .filter(|member| member.has_role(&clan.role_id));
        members.count()
    };
    let sizes = clans.iter().map(in_clan).collect();
    let has_several = |member: &Member| {
        let held = clans.iter().filter(|clan| member.has_role(&clan.role_id));
        held.count() > 1
    };
    let several: Vec<Member> = members.into_iter().filter(has_several).collect();
    let count = several.len();
    if count == 0 {
        task.end().await;
        return Ok(t("api.clan_dedupe_none").to_string());
    }
    task.advance(0, count).await;

    let state = SeasonState::of_server(db, guild_id.as_str()).await?;
    let lang = spoken_on(db, &guild_id).await;
    let cleanup = Cleanup {
        db: db.clone(),
        guild_id: guild_id.clone(),
        data_id,
        season: state.map_or(1, |state| state.current_clan_season),
        clans,
        sizes,
        reason: lang.get("bot.x3_clan_dedupe_reason").to_string(),
    };
    run_in_background("nettoyage des clans multiples", async move {
        cleanup.run(&several, &mut task).await;
        task.end().await;
        Ok::<_, DbErr>(())
    });

    let details =
        format!("Nettoyage lancé pour {count} membre(s) portant plusieurs rôles de clan.");
    let action = "Nettoyage des clans multiples";
    record_change(engine, &guild_id, who, action, &details).await;
    Ok(tf("api.clan_dedupe_started", &[count]))
}

impl Cleanup {
    async fn run(mut self, members: &[Member], task: &mut Followed) {
        for (place, member) in members.iter().enumerate() {
            if let Err(error) = self.keep_one(member).await {
                let (guild_id, user_id) = (&self.guild_id, member.id());
                tracing::warn!(
                    ?error,
                    guild_id,
                    user_id,
                    "membre laissé dans plusieurs clans"
                );
            }
            task.advance(place + 1, members.len()).await;
            tokio::time::sleep(MEMBER_PAUSE).await;
        }
    }

    /// Keeps the clan the member brought the most to this season, the smallest one when
    /// they brought nothing. Their points of the others follow them.
    async fn keep_one(&mut self, member: &Member) -> Result<(), Failure> {
        let accounts = accounts_of(&self.db, &self.data_id, member.id()).await?;
        let accounts: Vec<&str> = accounts.iter().map(String::as_str).collect();
        let points = points_in_clans(&self.db, &self.data_id, self.season, &accounts).await?;
        let mut held: Vec<usize> = (0..self.clans.len())
            .filter(|index| member.has_role(&self.clans[*index].role_id))
            .collect();
        held.sort_by_key(|index| {
            let brought = points.get(&self.clans[*index].id).copied().unwrap_or(0);
            (Reverse(brought), self.sizes[*index])
        });
        let Some((kept, left)) = held.split_first() else {
            return Ok(());
        };
        let taken = left.iter().map(|index| self.clans[*index].role_id.as_str());
        let taken: Vec<&str> = taken.collect();
        roles::give_and_take(&self.guild_id, member.id(), &[], &taken, &self.reason).await?;
        let kept = &self.clans[*kept].id;
        for index in left {
            self.sizes[*index] = self.sizes[*index].saturating_sub(1);
            let from = &self.clans[*index].id;
            move_points(&self.db, &self.data_id, &accounts, from, kept, self.season).await?;
        }
        Ok(())
    }
}
