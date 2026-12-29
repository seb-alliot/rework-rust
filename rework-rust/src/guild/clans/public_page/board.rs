//! The whole page: every clan with the best of its members.
use runique::sea_orm::DerivePartialModel;
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    answers::{Bettor, BettorRewards, Board, Closed, Ranked, ShownClan},
    bets::{self, SETTLED, SettledBet},
    debts::{self, ReadDebts},
    people::{Clans, People},
    scores,
};
use crate::bets::standings::{Bonuses, Standing, laureates};
use base_cache::shared_with_bot::{keep_text, kept_text};
use base_database::data_server::data_server;
use base_discord::server_content::server;
use base_web::response::{Failure, written};
use base_writing::format::iso_date;
use entities_community_life::{
    clan, clan_contribution_event as event, clan_member_contribution as contribution,
};
use entities_games::clan_bet as bet;
use entities_servers::guild;
use guild_core::public_page::{key_in_language, shown_server};
use guild_progression::clans::WHOLE_CLAN;

const SECONDS_KEPT: u64 = 30;
/// Those further down are found by the search, with their rank.
const MOST_RANKED: usize = 25;
const MOST_SCORES: u64 = 20;
/// The ranking of who bets is right over what is read; nobody goes back further.
const MOST_BETS_READ: u64 = 5000;
const MOST_BETS_SHOWN: usize = 20;
const MOST_BETTORS: usize = 10;

#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Settings {
    clans_enabled: bool,
    current_clan_season: i32,
    clan_season_starts_at: Option<NaiveDateTime>,
    clan_season_ends_at: Option<NaiveDateTime>,
    bets_enabled: bool,
    bet_allow_debt: bool,
    bet_season_reward_enabled: bool,
    bet_season_reward_role_id: Option<String>,
    bet_reward_top1: i32,
    bet_reward_top2: i32,
    bet_reward_top3: i32,
}

impl Settings {
    fn bonuses(&self) -> Bonuses {
        Bonuses(
            [
                self.bet_reward_top1,
                self.bet_reward_top2,
                self.bet_reward_top3,
            ]
            .map(i64::from),
        )
    }
}

/// What someone brought to a clan: the clan, the member, the points.
type Brought = (String, String, i32);

/// The bets of the season, and the ranking of who bets.
#[derive(Default)]
struct Betting {
    settled: Vec<SettledBet>,
    best: Vec<(Standing, Option<(usize, i64)>)>,
}

async fn betting(db: &ADb, data_id: &str, settings: &Settings) -> Result<Betting, DbErr> {
    if !settings.bets_enabled {
        return Ok(Betting::default());
    }
    let bets = search!(bet::Entity =>
        GuildId eq data_id, Season eq settings.current_clan_season, Status eq SETTLED, desc ResolvedAt)
    .limit(MOST_BETS_READ)
    .all(db)
    .await?;
    let mut settled = bets::with_members(db, bets).await?;
    let mut standings = bets::ranking(db, data_id, &settled).await?;
    settled.truncate(MOST_BETS_SHOWN);
    // What the end of the season would give as things stand, by its own rule.
    let podium = if settings.bet_season_reward_enabled {
        laureates(&standings, settings.bonuses())
    } else {
        Vec::new()
    };
    standings.truncate(MOST_BETTORS);
    let best = standings.into_iter().map(|standing| {
        let place = podium.iter().find(|one| one.user_id == standing.user_id);
        let place = place.map(|one| (one.rank, one.reward));
        (standing, place)
    });
    Ok(Betting {
        best: best.collect(),
        settled,
    })
}

/// The members of a clan who scored, best first; those equal share their rank.
fn best_of<'a>(brought: &'a [Brought], clan_id: &str) -> Vec<(usize, &'a str, i32)> {
    let scored = brought
        .iter()
        .filter(|(clan, user_id, xp)| clan == clan_id && user_id != WHOLE_CLAN && *xp > 0);
    let mut best: Vec<(usize, &str, i32)> = Vec::new();
    for (index, (_, user_id, xp)) in scored.take(MOST_RANKED).enumerate() {
        let rank = match best.last() {
            Some((rank, _, before)) if before == xp => *rank,
            _ => index + 1,
        };
        best.push((rank, user_id, *xp));
    }
    best
}

fn shown_clan(
    clan: &clan::Model,
    brought: &[Brought],
    sizes: &HashMap<String, i64>,
    clans: &Clans,
    people: &People,
) -> ShownClan {
    let of_clan = brought.iter().filter(|(clan_id, ..)| *clan_id == clan.id);
    let best = best_of(brought, &clan.id);
    ShownClan {
        id: clan.id.clone(),
        name: clan.name.clone(),
        description: clan.description.clone(),
        role_id: clan.role_id.clone(),
        role_color: clans.color_of_role(&clan.role_id),
        total_xp: of_clan.map(|(.., xp)| i64::from(*xp)).sum(),
        member_count: sizes.get(&clan.role_id).copied().unwrap_or(0),
        top_participants: best
            .into_iter()
            .map(|(rank, user_id, xp)| Ranked {
                user_id: user_id.to_string(),
                rank,
                xp,
                face: people.face(user_id),
            })
            .collect(),
    }
}

/// Who the page names.
async fn people_of(
    db: &ADb,
    guild_id: &str,
    (clans, brought): (&Clans, &[Brought]),
    events: &[event::Model],
    betting: &Betting,
    debts: Option<&ReadDebts>,
) -> Result<People, DbErr> {
    let best = clans.all.iter().flat_map(|clan| best_of(brought, &clan.id));
    let mut user_ids: Vec<&str> = best.map(|(_, user_id, _)| user_id).collect();
    user_ids.extend(events.iter().map(|event| event.user_id.as_str()));
    user_ids.extend(betting.settled.iter().flat_map(SettledBet::user_ids));
    user_ids.extend(betting.best.iter().map(|(one, _)| one.user_id.as_str()));
    if let Some(debts) = debts {
        user_ids.extend(debts.lines.iter().map(|line| line.user_id.as_str()));
    }
    People::read(db, guild_id, user_ids).await
}

async fn sizes_of_roles(guild_id: &str) -> HashMap<String, i64> {
    server::ask_role_sizes(guild_id)
        .await
        .unwrap_or_else(|error| {
            tracing::warn!(%error, guild_id, "effectif des clans illisible sur Discord");
            HashMap::new()
        })
}

async fn debts_shown(
    db: &ADb,
    data_id: &str,
    settings: &Settings,
) -> Result<Option<ReadDebts>, DbErr> {
    if !settings.bets_enabled || !settings.bet_allow_debt {
        return Ok(None);
    }
    debts::read(db, data_id).await.map(Some)
}

/// The page as JSON, the same for every visitor: kept for a moment, under the
/// key any write of the dashboard empties.
pub async fn board(engine: &AEngine, guild_id: &str) -> Result<String, Failure> {
    let key = key_in_language(format!("guild:{guild_id}:public-clans"));
    if let Some(kept) = kept_text(engine, &key).await {
        return Ok(kept);
    }
    let db = &engine.db;
    let settings: Option<Settings> = guild::Entity::find_by_id(guild_id)
        .into_partial_model()
        .one(db)
        .await?;
    let Some(settings) = settings.filter(|settings| settings.clans_enabled) else {
        return written(&Closed {
            enabled: false,
            server: shown_server(guild_id).await,
            clans: [],
        });
    };
    let data_id = data_server(db, guild_id).await;
    let data_id = data_id.as_str();
    let season = settings.current_clan_season;
    let brought = search!(contribution::Entity => GuildId eq data_id, Season eq season, desc Xp)
        .into_select()
        .select_only()
        .columns([
            contribution::Column::ClanId,
            contribution::Column::UserId,
            contribution::Column::Xp,
        ])
        .into_tuple::<Brought>()
        .all(db);
    let events = search!(event::Entity => GuildId eq data_id, Season eq season, desc CreatedAt)
        .limit(MOST_SCORES)
        .all(db);
    let (clans, brought, events, betting, debts) = tokio::try_join!(
        Clans::read(db, guild_id, data_id),
        brought,
        events,
        betting(db, data_id, &settings),
        debts_shown(db, data_id, &settings),
    )?;
    let named = (&clans, brought.as_slice());
    let people = people_of(db, guild_id, named, &events, &betting, debts.as_ref()).await?;
    let (server, sizes) = tokio::join!(shown_server(guild_id), sizes_of_roles(guild_id));
    let debts = match &debts {
        Some(debts) => Some(debts::shown(guild_id, debts, &clans, &people).await),
        None => None,
    };

    let role_id = settings.bet_season_reward_role_id.as_deref();
    let role = role_id.and_then(|role_id| clans.role(role_id));
    let rewards = settings.bets_enabled && settings.bet_season_reward_enabled;
    let bettors = betting.best.into_iter();
    let bettors: Vec<Bettor> = bettors
        .map(|(standing, place)| bets::bettor(standing, &people, place))
        .collect();
    let settled = betting.settled.iter();
    let shown = clans.all.iter();
    let shown = shown.map(|clan| shown_clan(clan, &brought, &sizes, &clans, &people));
    let scores = events.into_iter();
    let page = Board {
        enabled: true,
        bets_enabled: settings.bets_enabled,
        recent_bets: settled
            .map(|settled| bets::shown(settled, &clans, &people))
            .collect(),
        bettors,
        bettor_rewards: rewards.then(|| BettorRewards {
            top1: settings.bet_reward_top1,
            top2: settings.bet_reward_top2,
            top3: settings.bet_reward_top3,
            role_name: role.map(|role| role.name.clone()),
            role_color: role.and_then(|role| clans.color_of_role(&role.id)),
        }),
        debts_enabled: debts.is_some(),
        debts,
        current_clan_season: season,
        clan_season_starts_at: settings.clan_season_starts_at.as_ref().map(iso_date),
        clan_season_ends_at: settings.clan_season_ends_at.as_ref().map(iso_date),
        server,
        clans: shown.collect(),
        recent_scores: scores
            .map(|event| scores::shown(event, &clans, &people))
            .collect(),
    };
    let page = written(&page)?;
    keep_text(engine, &key, &page, SECONDS_KEPT).await;
    Ok(page)
}
