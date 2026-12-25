//! `GET /clans/bets`: the latest bets, and the points members owe. A debt
//! outlives the seasons: they are listed whatever the one under way.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use sea_orm::QueryTrait;

use super::{CLANS, LEVELING};
use base::{
    common::{web::response::Failure, writing::format::iso_date},
    discord::people::identities,
};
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

/// The states of a bet nobody settled yet.
const OPEN: [&str; 3] = ["PENDING", "LOCKED", "ACTIVE"];
/// Those who bet, and those who refused to.
const JOINED: &str = "JOINED";
const DECLINED: &str = "DECLINED";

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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownMember<'a> {
    pub user_id: &'a str,
    pub display_name: Option<&'a str>,
    pub clan_name: Option<&'a String>,
    pub status: &'a str,
    pub engaged: i32,
    pub debt: i32,
    pub payout: i32,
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

fn shown_bet(
    bet: &bet::Model,
    sides: &[side::Model],
    participants: &[participant::Model],
    names: &Names,
) -> Value {
    let own: Vec<&participant::Model> = participants
        .iter()
        .filter(|one| one.bet_id == bet.id)
        .collect();
    let (mut pot, mut on_credit) = (0_i64, 0_i64);
    for one in own.iter().filter(|one| one.status == JOINED) {
        pot += i64::from(one.escrow) + i64::from(one.debt);
        on_credit += i64::from(one.debt);
    }
    let sides: Vec<Value> = sides
        .iter()
        .filter(|side| side.bet_id == bet.id)
        .map(|side| {
            let members: Vec<_> = own
                .iter()
                .filter(|one| one.side_id == side.id && one.status != DECLINED)
                .map(|one| shown_member(one, names))
                .collect();
            json!({
                "id": side.id,
                "label": side.label,
                "capacity": side.capacity,
                "won": bet.winning_side_id.as_ref() == Some(&side.id),
                "members": members,
            })
        })
        .collect();
    json!({
        "id": bet.id,
        "subject": bet.subject,
        "stake": bet.stake,
        "stakeMode": bet.stake_mode,
        "shape": bet.shape,
        "access": bet.access,
        "season": bet.season,
        "status": bet.status,
        "sides": sides,
        "pot": pot,
        "creditUsed": on_credit,
        "winningSideId": bet.winning_side_id,
        "resolvedById": bet.resolved_by_id,
        "resolvedAt": bet.resolved_at.as_ref().map(iso_date),
        "createdAt": iso_date(&bet.created_at),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BetsAnswer<'a> {
    pub bet_count: u64,
    pub debt_count: u64,
    pub bets: Vec<Value>,
    pub debts: Vec<ListedDebt<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedDebt<'a> {
    pub user_id: &'a str,
    pub display_name: Option<&'a str>,
    pub amount: i32,
    pub engaged: i64,
    pub firm: i64,
    pub source: &'a str,
    pub created_at: String,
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

    let bets = || bet::Entity::find().filter(bet::Column::GuildId.eq(data_id.as_str()));
    let debts = || {
        debt::Entity::find()
            .filter(debt::Column::GuildId.eq(data_id.as_str()))
            .filter(debt::Column::Amount.gt(0))
    };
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
        side::Entity::find()
            .filter(side::Column::BetId.is_in(bet_ids.iter().copied()))
            .order_by_asc(side::Column::Position)
            .all(db),
        participant::Entity::find()
            .filter(participant::Column::BetId.is_in(bet_ids.iter().copied()))
            .order_by_asc(participant::Column::JoinedAt)
            .all(db),
        at_stake(db, &data_id, &debtors),
    )?;

    let mut owed: Vec<Owed> = owed
        .into_iter()
        .map(|debt| {
            let at_stake = at_stake.get(&debt.user_id).copied().unwrap_or(0);
            Owed {
                at_stake: Ord::min(at_stake, i64::from(debt.amount)),
                debt,
            }
        })
        .collect();
    owed.sort_by_key(|owed| std::cmp::Reverse((owed.for_good(), owed.debt.amount)));
    owed.truncate(MOST_DEBTS_SHOWN);

    let clan_ids: HashSet<&str> = participants
        .iter()
        .filter_map(|one| one.clan_id.as_deref())
        .collect();
    let clans: Vec<(String, String)> = clan::Entity::find()
        .select_only()
        .columns([clan::Column::Id, clan::Column::Name])
        .filter(clan::Column::Id.is_in(clan_ids))
        .into_tuple()
        .all(db)
        .await?;
    let user_ids: HashSet<&str> = participants
        .iter()
        .map(|one| one.user_id.as_str())
        .chain(owed.iter().map(|owed| owed.debt.user_id.as_str()))
        .collect();
    let user_ids: Vec<&str> = user_ids.into_iter().collect();
    let names = Names {
        members: identities::of_members(db, &member.guild_id, &user_ids, PICTURE).await?,
        clans: clans.into_iter().collect(),
    };

    let bets: Vec<Value> = latest
        .iter()
        .map(|bet| shown_bet(bet, &sides, &participants, &names))
        .collect();
    let debts: Vec<_> = owed
        .iter()
        .map(|owed| ListedDebt {
            user_id: &owed.debt.user_id,
            display_name: names.of_member(&owed.debt.user_id),
            amount: owed.debt.amount,
            engaged: owed.at_stake,
            firm: owed.for_good(),
            source: &owed.debt.source,
            created_at: iso_date(&owed.debt.created_at),
        })
        .collect();
    Ok(Json(BetsAnswer {
        bet_count,
        debt_count,
        bets,
        debts,
    })
    .into_response())
}
