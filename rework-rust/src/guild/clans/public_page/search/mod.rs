//! What a visitor looks for: a member or a clan by its name, or the subject of
//! a bet. The page only has the best of each clan; here anyone is found, with
//! their true rank.
mod participants;

use runique::sea_orm::{Condition, QueryTrait};
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    answers::{Debtor, Found},
    bets::{self, SETTLED, SettledBet},
    debts,
    people::{Clans, People},
    scores,
};
use crate::bets::{at_stake, standings::Standing};
use base_database::data_server::data_server;
use base_discord::server_content::server::{self, Member};
use base_web::response::{Failure, written};
use base_writing::format::{is_discord_id, without_accents};
use entities_community_life::{clan_contribution_event as event, clan_point_debt as debt};
use entities_games::{clan_bet as bet, clan_bet_participant as participant};
use entities_servers::{guild, member_profile as profile};
use guild_progression::clans::{WHOLE_CLAN, main_accounts};
use participants::participants;

/// Fewer letters find nothing.
const LETTERS: usize = 2;
const MOST_MATCHES: usize = 200;
const MOST_READ: u64 = 200;
const MOST_SCORES: u64 = 50;
const MOST_BETS: u64 = 50;

/// What a search goes through.
struct Search<'a> {
    db: &'a ADb,
    guild_id: &'a str,
    data_id: &'a str,
    season: i32,
    /// As the visitor wrote it.
    words: &'a str,
    clans: Clans,
    members: Arc<Vec<Member>>,
    user_ids: Vec<String>,
    clan_ids: Vec<String>,
}

impl Search<'_> {
    fn member(&self, user_id: &str) -> Option<&Member> {
        self.members.iter().find(|member| member.id() == user_id)
    }

    fn user_ids(&self) -> Vec<&str> {
        self.user_ids.iter().map(String::as_str).collect()
    }
}

/// The members whose name has the words: those on the server first, then those
/// the database remembers.
async fn matching_members(
    db: &ADb,
    data_id: &str,
    words: &str,
    members: &[Member],
) -> Result<Vec<String>, DbErr> {
    let wanted = without_accents(words);
    let has_it = |name: &str| str::contains(&without_accents(name), &wanted);
    let mut found: Vec<String> = Vec::new();
    if is_discord_id(words) {
        found.push(words.to_string());
    }
    let here = members.iter();
    let here = here.filter(|one| has_it(one.shown_name()) || has_it(&one.user.username));
    found.extend(here.map(|one| one.id().to_string()).take(MOST_MATCHES));
    if found.len() < MOST_MATCHES {
        let written: Vec<String> = search!(profile::Entity => GuildId eq data_id,
            or(DisplayName icontains words, GlobalName icontains words))
        .into_select()
        .select_only()
        .column(profile::Column::UserId)
        .limit(MOST_READ)
        .into_tuple()
        .all(db)
        .await?;
        found.extend(written);
    }
    let mut seen = HashSet::new();
    found.retain(|user_id| seen.insert(user_id.clone()));
    found.truncate(MOST_MATCHES);
    Ok(found)
}

/// The points of the members found, and those the clans found were given.
async fn events(search: &Search<'_>) -> Result<Vec<event::Model>, DbErr> {
    let clan_ids = search.clan_ids.iter().map(String::as_str);
    let of_clans = Condition::all()
        .add(event::Column::ClanId.is_in(clan_ids))
        .add(event::Column::UserId.eq(WHOLE_CLAN));
    let theirs = Condition::any()
        .add(event::Column::UserId.is_in(search.user_ids()))
        .add(of_clans);
    search!(event::Entity => GuildId eq search.data_id, Season eq search.season)
        .filter(theirs)
        .order_by_desc(event::Column::CreatedAt)
        .limit(MOST_SCORES)
        .all(search.db)
        .await
}

/// The settled bets on the subject looked for, or of a member or clan found.
async fn settled_bets(search: &Search<'_>) -> Result<Vec<SettledBet>, DbErr> {
    let of_found = participant::Entity::find()
        .select_only()
        .column(participant::Column::BetId)
        .filter(
            Condition::any()
                .add(participant::Column::UserId.is_in(search.user_ids()))
                .add(participant::Column::ClanId.is_in(search.clan_ids.iter().map(String::as_str))),
        )
        .into_query();
    let wanted = search_cond!(search.db => bet::Entity => or("subject" icontains search.words))
        .add(bet::Column::Id.in_subquery(of_found));
    let bets = search!(bet::Entity =>
        GuildId eq search.data_id, Season eq search.season, Status eq SETTLED)
    .filter(wanted)
    .order_by_desc(bet::Column::ResolvedAt)
    .limit(MOST_BETS)
    .all(search.db)
    .await?;
    bets::with_members(search.db, bets).await
}

/// The ranking of those found alone: all their bets were read, not those of
/// who they bet against.
async fn bettors(search: &Search<'_>, settled: &[SettledBet]) -> Result<Vec<Standing>, DbErr> {
    let user_ids = search.user_ids();
    let theirs = settled.iter();
    let theirs = theirs.filter(|settled| settled.user_ids().any(|id| user_ids.contains(&id)));
    let (mut standings, mains) = tokio::try_join!(
        bets::ranking(search.db, search.data_id, theirs),
        main_accounts(search.db, search.data_id, &user_ids),
    )?;
    let mains: HashSet<&String> = mains.values().collect();
    standings.retain(|standing| mains.contains(&standing.user_id));
    Ok(standings)
}

/// What `words` find, as JSON.
pub async fn find(engine: &AEngine, guild_id: &str, words: &str) -> Result<String, Failure> {
    let db = &engine.db;
    let words = words.trim();
    if words.chars().count() < LETTERS {
        return written(&Found::default());
    }
    let settings: Option<(bool, i32, bool, bool)> = guild::Entity::find_by_id(guild_id)
        .select_only()
        .columns([
            guild::Column::ClansEnabled,
            guild::Column::CurrentClanSeason,
            guild::Column::BetsEnabled,
            guild::Column::BetAllowDebt,
        ])
        .into_tuple()
        .one(db)
        .await?;
    let Some((true, season, has_bets, has_debts)) = settings else {
        return written(&Found::default());
    };
    let data_id = data_server(db, guild_id).await;
    let (clans, members) = tokio::join!(
        Clans::read(db, guild_id, &data_id),
        server::all_members(guild_id),
    );
    let clans = clans?;
    let members = members.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, "membres illisibles : recherche dans la base seule");
        Arc::new(Vec::new())
    });
    let user_ids = matching_members(db, &data_id, words, &members).await?;
    let wanted = without_accents(words);
    let named = clans.all.iter();
    let named = named.filter(|clan| str::contains(&without_accents(&clan.name), &wanted));
    let clan_ids: Vec<String> = named.map(|clan| clan.id.clone()).collect();
    if user_ids.is_empty() && clan_ids.is_empty() && !has_bets {
        return written(&Found::default());
    }
    let search = Search {
        db,
        guild_id,
        data_id: &data_id,
        season,
        words,
        clans,
        members,
        user_ids,
        clan_ids,
    };

    let ((participants, match_counts), events) =
        tokio::try_join!(participants(&search), events(&search))?;
    let (settled, owed) = if has_bets {
        let user_ids = if has_debts {
            search.user_ids()
        } else {
            Vec::new()
        };
        tokio::try_join!(
            settled_bets(&search),
            search!(debt::Entity => GuildId eq search.data_id, Amount gt 0, UserId in (user_ids),
                desc Amount)
            .limit(MOST_READ)
            .all(db),
        )?
    } else {
        (Vec::new(), Vec::new())
    };
    let debtors: Vec<&str> = owed.iter().map(|debt| debt.user_id.as_str()).collect();
    let mut named: Vec<&str> = debtors.clone();
    named.extend(events.iter().map(|event| event.user_id.as_str()));
    named.extend(settled.iter().flat_map(SettledBet::user_ids));
    let bettors = bettors(&search, &settled).await?;
    named.extend(bettors.iter().map(|standing| standing.user_id.as_str()));
    let (people, engaged) = tokio::try_join!(
        People::read(db, guild_id, named),
        at_stake(db, search.data_id, &debtors),
    )?;
    let clans = &search.clans;
    let debts = owed.iter().map(|line| {
        let engaged = engaged.get(&line.user_id).copied().unwrap_or(0);
        debts::debtor(line, engaged, search.member(&line.user_id), clans, &people)
    });
    let debts: Vec<Debtor> = debts.collect();
    written(&Found {
        participants,
        match_counts,
        bets: settled
            .iter()
            .map(|settled| bets::shown(settled, clans, &people))
            .collect(),
        // It tells nothing of the whole season: nobody has a step of the podium.
        bettors: bettors
            .into_iter()
            .map(|standing| bets::bettor(standing, &people, None))
            .collect(),
        debts,
        scores: events
            .into_iter()
            .map(|event| scores::shown(event, clans, &people))
            .collect(),
    })
}
