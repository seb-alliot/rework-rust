//! The best bettors of a season: points in the season that opens, and a role for
//! the first.
use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use super::ending::Ending;
use crate::{
    bets::standings::{Bonuses, Laureate, laureates},
    public_page::bets::{SETTLED, SettledBet, ranking, with_members},
    settings::ShownSettings,
};
use base_discord::{
    DiscordError,
    members::roles,
    server_content::server::{Member, ask_member, ask_members},
};
use entities_games::{clan_bet as bet, clan_bet_season_award as award};
use guild_progression::clans::{
    KnownClan, accounts_of,
    contributions::{Points, credit, source::BET_PODIUM},
    member_points::clan_among,
    of_server,
};

/// How many settled bets are read at once.
const PAGE: u64 = 500;

/// What someone on the podium really got.
pub struct Rewarded {
    pub laureate: Laureate,
    pub wins: i64,
    /// The account they have on the server; none for who left.
    pub member_id: Option<String>,
    pub credited: i64,
    pub debt_repaid: i64,
}

async fn settled_bets(db: &ADb, data_id: &str, season: i32) -> Result<Vec<SettledBet>, DbErr> {
    let mut settled: Vec<SettledBet> = Vec::new();
    loop {
        let mut page = search!(bet::Entity =>
            GuildId eq data_id, Season eq season, Status eq SETTLED,
            WinningSideId not_null, asc Id)
        .limit(PAGE);
        if let Some(last) = settled.last() {
            page = page.filter(bet::Column::Id.gt(last.bet.id.as_str()));
        }
        let page = page.all(db).await?;
        if page.is_empty() {
            return Ok(settled);
        }
        settled.extend(with_members(db, page).await?);
    }
}

/// Marks the season as rewarded; `false` when it was already. The mark comes
/// first: two ends of the same season can't both pay.
async fn mark(db: &ADb, data_id: &str, season: i32) -> Result<bool, DbErr> {
    let marked = award::Entity::insert_many([award::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id.to_string()),
        season: Set(season),
        ..Default::default()
    }])
    .on_conflict_do_nothing_on([award::Column::GuildId, award::Column::Season])
    .exec_without_returning(db)
    .await?;
    Ok(matches!(marked, runique::sea_orm::TryInsertResult::Inserted(rows) if rows > 0))
}

/// Writes how much the podium got.
async fn count(db: &ADb, data_id: &str, season: i32, rewarded: &[Rewarded]) -> Result<(), DbErr> {
    let points = rewarded.iter().map(|one| one.credited + one.debt_repaid);
    let points = Iterator::sum::<i64>(points);
    award::Entity::update_many()
        .set(award::ActiveModel {
            laureates: Set(i32::try_from(rewarded.len()).unwrap_or(i32::MAX)),
            awarded_points: Set(i32::try_from(points).unwrap_or(i32::MAX)),
            ..Default::default()
        })
        .filter(award::Column::GuildId.eq(data_id))
        .filter(award::Column::Season.eq(season))
        .exec(db)
        .await?;
    Ok(())
}

/// The title is one of a season: those who had it give it back.
async fn take_title_back(guild_id: &str, role_id: &str, reason: &str) -> Result<(), DiscordError> {
    let members = ask_members(guild_id).await?;
    for member in members.iter().filter(|member| member.has_role(role_id)) {
        if let Err(error) = roles::take(guild_id, member.id(), role_id, reason).await {
            let user_id = member.id();
            tracing::warn!(%error, guild_id, user_id, "titre de parieur non retiré");
        }
    }
    Ok(())
}

/// The laureate on the server, under any of their accounts: the ranking keeps one,
/// which may be the one that left.
async fn on_server(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    user_id: &str,
) -> Result<Option<Member>, DbErr> {
    for account in accounts_of(db, data_id, user_id).await? {
        match ask_member(guild_id, &account).await {
            Ok(Some(member)) => return Ok(Some(member)),
            Ok(None) => {}
            Err(error) => tracing::warn!(%error, guild_id, account, "lauréat illisible"),
        }
    }
    Ok(None)
}

/// Pays the bonus. Without a clan there is no line for it: only the title stays.
async fn pay(
    db: &ADb,
    ending: &Ending,
    clans: &[KnownClan],
    laureate: &Laureate,
    member: &Member,
) -> (i64, i64) {
    let Some(clan) = clan_among(clans, member).filter(|_| laureate.reward > 0) else {
        return (0, 0);
    };
    let from = BET_PODIUM
        .get(laureate.rank - 1)
        .copied()
        .unwrap_or(BET_PODIUM[2]);
    let user_id = laureate.user_id.as_str();
    let points = Points::new(&clan.id, user_id, ending.next, laureate.reward);
    let paid = credit(
        db,
        &ending.guild_id,
        points,
        from,
        |credited| credited.granted + credited.debt_repaid,
        None,
    );
    match paid.await {
        Ok(credited) => (credited.granted, credited.debt_repaid),
        Err(error) => {
            tracing::error!(%error, user_id, "prime de parieur non versée");
            (0, 0)
        }
    }
}

/// Rewards the podium of the season that ended, once. The points go to the next
/// one: in the other, nobody would see them.
pub(super) async fn reward(
    db: &ADb,
    ending: &Ending,
    settings: &ShownSettings<'_>,
    lang: &Lang,
) -> Result<Vec<Rewarded>, DbErr> {
    let (guild_id, data_id) = (ending.guild_id.as_str(), ending.data_id.as_str());
    if !settings.bets_enabled || !settings.bet_season_reward_enabled {
        return Ok(Vec::new());
    }
    let settled = settled_bets(db, data_id, ending.ended).await?;
    let standings = ranking(db, data_id, &settled).await?;
    let steps = [
        settings.bet_reward_top1,
        settings.bet_reward_top2,
        settings.bet_reward_top3,
    ];
    let podium = laureates(&standings, Bonuses(steps.map(i64::from)));
    if podium.is_empty() {
        return Ok(Vec::new());
    }
    if !mark(db, data_id, ending.ended).await? {
        tracing::warn!(
            guild_id,
            "primes des parieurs déjà versées pour cette saison"
        );
        return Ok(Vec::new());
    }

    let clans = of_server(db, data_id).await?;
    let season = ToString::to_string(&ending.ended);
    let said = |key: &str| lang.get(key).replace("{season}", &season);
    let title = settings.bet_season_reward_role_id;
    if let Some(role_id) = title {
        let reason = said("bot.y4_clanBet_audit_rotation");
        if let Err(error) = take_title_back(guild_id, role_id, &reason).await {
            tracing::warn!(%error, guild_id, "titre de parieur non repris");
        }
    }
    let mut rewarded = Vec::new();
    for laureate in podium {
        // The season is marked: a failure here must not cost the others theirs.
        let member = match on_server(db, guild_id, data_id, &laureate.user_id).await {
            Ok(member) => member,
            Err(error) => {
                tracing::error!(%error, guild_id, "comptes liés du lauréat illisibles");
                None
            }
        };
        let mut paid = (0, 0);
        if let Some(member) = &member {
            if let Some(role_id) = title.filter(|_| laureate.rank == 1) {
                let reason = said("bot.y4_clanBet_audit_top");
                let given = roles::give(guild_id, member.id(), role_id, &reason).await;
                if let Err(error) = given {
                    tracing::warn!(%error, guild_id, role_id, "titre de parieur non donné");
                }
            }
            paid = pay(db, ending, &clans, &laureate, member).await;
        }
        let standing = standings.iter().find(|one| one.user_id == laureate.user_id);
        rewarded.push(Rewarded {
            wins: standing.map_or(0, |one| one.wins),
            member_id: member.map(|member| member.id().to_string()),
            credited: paid.0,
            debt_repaid: paid.1,
            laureate,
        });
    }
    count(db, data_id, ending.ended, &rewarded).await?;
    Ok(rewarded)
}
