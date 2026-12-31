//! `GET /clans/bets`: the latest bets, and the points members owe. A debt
//! outlives the seasons: they are listed whatever the one under way.
//!
//! Then the bets themselves, `clanBetService.ts` of the bot. A bet is always sides that
//! dispute a pot: a duel has two of one place. Everyone pays as they come in, and a bet
//! that ends without a winner gives the stakes back. Each action holds the bet in one
//! transaction; Discord is told after.
mod answers;
pub mod betting;
mod card;
pub mod entries;
pub mod expiry;
mod moved_points;
pub mod opening;
pub mod overview;
pub(crate) mod refunds;
mod rules;
mod shown;
pub mod single_refund;
pub mod standings;
pub mod verdict;
pub mod whole_bet;
pub mod words;

pub use answers::{BetsAnswer, ListedDebt, ShownBet, ShownMember, ShownSide};
use runique::{prelude::*, sea_orm::QueryTrait};

use super::{CLANS, LEVELING};
use base_discord_people::identities;
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_community_life::{clan, clan_point_debt as debt};
use entities_games::{clan_bet as bet, clan_bet_participant as participant, clan_bet_side as side};
use guild_core::{
    access::Own,
    features::sections::{self, Sections},
    network::data_server,
};

const MOST_BETS: u64 = 50;
/// More than the debts shown: they are sorted by what is owed for good, which
/// doesn't follow their amount.
const MOST_DEBTS_READ: u64 = 200;
const MOST_DEBTS_SHOWN: usize = 50;
/// The size of the pictures, in pixels.
const PICTURE: u16 = 128;

/// The sign-ups are open.
const PENDING: &str = "PENDING";
/// The TypeScript bot is working on it.
const LOCKED: &str = "LOCKED";
const ACTIVE: &str = "ACTIVE";
const RESOLVED: &str = "RESOLVED";
const REFUNDED: &str = "REFUNDED";
/// The states of a bet nobody settled yet.
pub(crate) const OPEN: [&str; 3] = [PENDING, LOCKED, ACTIVE];
/// Those who bet, those a seat is kept for, and those who refused to.
pub(crate) const JOINED: &str = "JOINED";
const INVITED: &str = "INVITED";
const DECLINED: &str = "DECLINED";
/// The access of a bet anyone may join.
const OPEN_TO_ALL: &str = "OPEN";
/// The shape of a bet where each one is their own side.
const POOL: &str = "POOL";

/// A debt, and the part of it still at stake in open bets.
struct Owed {
    debt: debt::Model,
    at_stake: i64,
}

impl Owed {
    /// What can no longer go away by itself.
    fn for_good(&self) -> i64 {
        Ord::max(0, i64::from(self.debt.amount) - self.at_stake)
    }
}

/// What the members `user_ids` put at stake on credit in the bets still open.
pub(super) async fn at_stake<C: ConnectionTrait>(
    db: &C,
    data_id: &str,
    user_ids: &[&str],
) -> Result<HashMap<String, i64>, DbErr> {
    if user_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let open = bet::Entity::find()
        .select_only()
        .column(bet::Column::Id)
        .filter(bet::Column::GuildId.eq(data_id))
        .filter(bet::Column::Status.is_in(OPEN))
        .into_query();
    let sums: Vec<(String, Option<i64>)> = participant::Entity::find()
        .select_only()
        .column(participant::Column::UserKey)
        .column_as(participant::Column::Debt.sum(), "at_stake")
        .filter(participant::Column::Status.eq(JOINED))
        .filter(participant::Column::Debt.gt(0))
        .filter(participant::Column::UserKey.is_in(user_ids.iter().copied()))
        .filter(participant::Column::BetId.in_subquery(open))
        .group_by(participant::Column::UserKey)
        .into_tuple()
        .all(db)
        .await?;
    Ok(sums
        .into_iter()
        .map(|(user_id, sum)| (user_id, sum.unwrap_or(0)))
        .collect())
}

/// What is at stake on credit in the open bets of the whole server.
pub(super) async fn stake_of_all(db: &ADb, data_id: &str) -> Result<i64, DbErr> {
    let open = bet::Entity::find()
        .select_only()
        .column(bet::Column::Id)
        .filter(bet::Column::GuildId.eq(data_id))
        .filter(bet::Column::Status.is_in(OPEN))
        .into_query();
    let sum: Option<Option<i64>> = search!(participant::Entity => Status eq JOINED, Debt gt 0)
        .filter(participant::Column::BetId.in_subquery(open))
        .into_select()
        .select_only()
        .column_as(participant::Column::Debt.sum(), "at_stake")
        .into_tuple()
        .one(db)
        .await?;
    Ok(sum.flatten().unwrap_or(0))
}

/// The debts shown, what is owed for good first.
fn largest_debts(debts: Vec<debt::Model>, at_stake: &HashMap<String, i64>) -> Vec<Owed> {
    let owed = debts.into_iter().map(|debt| {
        let at_stake = at_stake.get(&debt.user_id).copied().unwrap_or(0);
        Owed {
            at_stake: Ord::min(at_stake, i64::from(debt.amount)),
            debt,
        }
    });
    let mut owed: Vec<Owed> = owed.collect();
    owed.sort_by_key(|owed| std::cmp::Reverse((owed.for_good(), owed.debt.amount)));
    owed.truncate(MOST_DEBTS_SHOWN);
    owed
}

fn listed_debt<'a>(owed: &'a Owed, names: &'a Names) -> ListedDebt<'a> {
    ListedDebt {
        user_id: &owed.debt.user_id,
        display_name: names.of_member(&owed.debt.user_id),
        amount: owed.debt.amount,
        engaged: owed.at_stake,
        firm: owed.for_good(),
        source: &owed.debt.source,
        created_at: iso_date(&owed.debt.created_at),
    }
}

/// The names the page shows.
struct Names {
    members: HashMap<String, identities::Identity>,
    clans: HashMap<String, String>,
}

impl Names {
    fn of_member(&self, user_id: &str) -> Option<&str> {
        self.members.get(user_id).map(|who| who.name.as_str())
    }
}

fn shown_member<'a>(one: &'a participant::Model, names: &'a Names) -> ShownMember<'a> {
    let clan = one.clan_id.as_ref().and_then(|id| names.clans.get(id));
    ShownMember {
        user_id: &one.user_id,
        display_name: names.of_member(&one.user_id),
        clan_name: clan,
        status: &one.status,
        engaged: one.escrow + one.debt,
        debt: one.debt,
        payout: one.payout,
    }
}

/// The rows of each bet, in the order they were read.
fn by_bet<T>(rows: &[T], bet_id: fn(&T) -> &str) -> HashMap<&str, Vec<&T>> {
    let mut of_bets: HashMap<&str, Vec<&T>> = HashMap::new();
    for row in rows {
        of_bets.entry(bet_id(row)).or_default().push(row);
    }
    of_bets
}

fn shown_bet<'a>(
    bet: &'a bet::Model,
    sides: &[&'a side::Model],
    participants: &[&'a participant::Model],
    names: &'a Names,
) -> ShownBet<'a> {
    let (mut pot, mut on_credit) = (0_i64, 0_i64);
    for one in participants.iter().filter(|one| one.status == JOINED) {
        pot += i64::from(one.escrow) + i64::from(one.debt);
        on_credit += i64::from(one.debt);
    }
    let sides = sides.iter().map(|side| {
        let members = participants.iter();
        let members = members.filter(|one| one.side_id == side.id && one.status != DECLINED);
        ShownSide {
            id: &side.id,
            label: &side.label,
            capacity: side.capacity,
            won: bet.winning_side_id.as_ref() == Some(&side.id),
            members: members.map(|one| shown_member(one, names)).collect(),
        }
    });
    ShownBet {
        id: &bet.id,
        subject: &bet.subject,
        stake: bet.stake,
        stake_mode: &bet.stake_mode,
        shape: &bet.shape,
        access: &bet.access,
        season: bet.season,
        status: &bet.status,
        sides: sides.collect(),
        pot,
        credit_used: on_credit,
        winning_side_id: bet.winning_side_id.as_deref(),
        resolved_by_id: bet.resolved_by_id.as_deref(),
        resolved_at: bet.resolved_at.as_ref().map(iso_date),
        created_at: iso_date(&bet.created_at),
    }
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let sections = Sections::of(db, &member, CLANS).await?;
    let may_read = member.access.can_manage_settings()
        || sections.rights(CLANS).can_view
        || sections.rights(LEVELING).can_view;
    if !may_read {
        return Err(sections::closed(CLANS));
    }
    let data_id = data_server(db, &member.guild_id).await;

    let bets = || search!(bet::Entity => GuildId eq data_id.as_str());
    let debts = || search!(debt::Entity => GuildId eq data_id.as_str(), Amount gt 0);
    let (latest, bet_count, owed, debt_count) = tokio::try_join!(
        bets()
            .order_by_desc(bet::Column::CreatedAt)
            .limit(MOST_BETS)
            .all(db),
        bets().count(db),
        debts()
            .order_by_desc(debt::Column::Amount)
            .limit(MOST_DEBTS_READ)
            .all(db),
        debts().count(db),
    )?;
    let debtors: Vec<&str> = owed.iter().map(|debt| debt.user_id.as_str()).collect();
    let bet_ids: Vec<&str> = latest.iter().map(|bet| bet.id.as_str()).collect();
    let (sides, participants, at_stake) = tokio::try_join!(
        search!(side::Entity => BetId in (bet_ids), asc Position).all(db),
        search!(participant::Entity => BetId in (bet_ids), asc JoinedAt).all(db),
        at_stake(db, &data_id, &debtors),
    )?;

    let owed = largest_debts(owed, &at_stake);
    let clan_ids: HashSet<&str> = participants
        .iter()
        .filter_map(|one| one.clan_id.as_deref())
        .collect();
    let clans = search!(clan::Entity => Id in (clan_ids))
        .into_select()
        .select_only()
        .columns([clan::Column::Id, clan::Column::Name])
        .into_tuple::<(String, String)>()
        .all(db);
    let user_ids: HashSet<&str> = participants
        .iter()
        .map(|one| one.user_id.as_str())
        .chain(owed.iter().map(|owed| owed.debt.user_id.as_str()))
        .collect();
    let user_ids: Vec<&str> = user_ids.into_iter().collect();
    let (clans, members) = tokio::try_join!(
        clans,
        identities::of_members(db, &member.guild_id, &user_ids, PICTURE),
    )?;
    let names = Names {
        members,
        clans: clans.into_iter().collect(),
    };

    let mut sides = by_bet(&sides, |side| &side.bet_id);
    let mut participants = by_bet(&participants, |one| &one.bet_id);
    let bets = latest.iter().map(|bet| {
        let sides = sides.remove(bet.id.as_str()).unwrap_or_default();
        let participants = participants.remove(bet.id.as_str()).unwrap_or_default();
        shown_bet(bet, &sides, &participants, &names)
    });
    let bets = bets.collect();
    let debts = owed.iter().map(|owed| listed_debt(owed, &names));
    let debts = debts.collect();
    Ok(Json(BetsAnswer {
        bet_count,
        debt_count,
        bets,
        debts,
    })
    .into_response())
}
