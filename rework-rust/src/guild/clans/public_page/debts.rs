//! What the members owe, clan by clan.
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    answers::{ClanDebts, Debtor, Debts},
    people::{Clans, People},
};
use crate::bets::{at_stake, stake_of_all};
use base_discord::server_content::server::{self, Member};
use base_writing::format::iso_date;
use entities_community_life::clan_point_debt as debt;

/// The debts read: the largest.
const MOST_READ: u64 = 200;
const MOST_SHOWN: usize = 10;

/// The debts of the server, before those who owe are named.
pub struct ReadDebts {
    pub lines: Vec<debt::Model>,
    engaged: HashMap<String, i64>,
    total: i64,
    total_engaged: i64,
    count: u64,
}

pub async fn read(db: &ADb, data_id: &str) -> Result<ReadDebts, DbErr> {
    let debts = || search!(debt::Entity => GuildId eq data_id, Amount gt 0);
    // Counted over all the lines: beyond those read, the page would tell less
    // than what the server owes.
    let total = debts()
        .into_select()
        .select_only()
        .column_as(debt::Column::Amount.sum(), "total")
        .into_tuple::<Option<i64>>()
        .one(db);
    let (lines, total, count, total_engaged) = tokio::try_join!(
        debts()
            .order_by_desc(debt::Column::Amount)
            .limit(MOST_READ)
            .all(db),
        total,
        debts().count(db),
        stake_of_all(db, data_id),
    )?;
    let debtors: Vec<&str> = lines.iter().map(|line| line.user_id.as_str()).collect();
    let engaged = at_stake(db, data_id, &debtors).await?;
    let total = total.flatten().unwrap_or(0);
    Ok(ReadDebts {
        engaged,
        lines,
        total,
        total_engaged: Ord::min(total, total_engaged),
        count,
    })
}

/// One who owes, in the clan they are in today: a debt follows the member, who
/// may change clans.
pub fn debtor(
    line: &debt::Model,
    engaged: i64,
    member: Option<&Member>,
    clans: &Clans,
    people: &People,
) -> Debtor {
    let clan = member.and_then(|member| clans.of_member(member));
    let amount = i64::from(line.amount);
    let engaged = engaged.clamp(0, Ord::max(0, amount));
    Debtor {
        user_id: line.user_id.clone(),
        face: people.face(&line.user_id),
        amount: line.amount,
        engaged,
        firm: Ord::max(0, amount - engaged),
        clan_id: clan.map(|clan| clan.id.clone()),
        clan_name: clan.map(|clan| clan.name.clone()),
        clan_color: clan.and_then(|clan| clans.color_of_role(&clan.role_id)),
        since: iso_date(&line.created_at),
    }
}

/// The members of the server, none when Discord doesn't answer: the debts are
/// then shown out of any clan.
async fn members_of(guild_id: &str) -> Arc<Vec<Member>> {
    server::all_members(guild_id).await.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, "membres illisibles : dettes affichées sans leur clan");
        Arc::new(Vec::new())
    })
}

pub async fn shown(guild_id: &str, debts: &ReadDebts, clans: &Clans, people: &People) -> Debts {
    if debts.lines.is_empty() {
        return Debts::default();
    }
    let members = members_of(guild_id).await;
    let members: HashMap<&str, &Member> = members.iter().map(|m| (m.id(), m)).collect();
    let debtors = debts.lines.iter().map(|line| {
        let engaged = debts.engaged.get(&line.user_id).copied().unwrap_or(0);
        let member = members.get(line.user_id.as_str()).copied();
        debtor(line, engaged, member, clans, people)
    });
    let mut debtors: Vec<Debtor> = debtors.collect();
    // What can no longer go away by itself comes first.
    debtors.sort_by_key(|debtor| std::cmp::Reverse((debtor.firm, debtor.amount)));

    let of_clan = |clan_id: Option<&str>| {
        let debtors = debtors.iter();
        let debtors = debtors.filter(|debtor| debtor.clan_id.as_deref() == clan_id);
        debtors.cloned().collect::<Vec<Debtor>>()
    };
    let by_clan = clans.all.iter().map(|clan| {
        let mut debtors = of_clan(Some(&clan.id));
        let total_debt = debtors.iter().map(|debtor| i64::from(debtor.amount)).sum();
        let total_engaged = debtors.iter().map(|debtor| debtor.engaged).sum();
        let debtor_count = debtors.len();
        debtors.truncate(MOST_SHOWN);
        ClanDebts {
            id: clan.id.clone(),
            name: clan.name.clone(),
            role_color: clans.color_of_role(&clan.role_id),
            total_debt,
            total_engaged,
            debtor_count,
            debtors,
        }
    });
    let mut by_clan: Vec<ClanDebts> = by_clan.collect();
    by_clan.sort_by_key(|clan| std::cmp::Reverse(clan.total_debt));
    let mut unaffiliated = of_clan(None);
    unaffiliated.truncate(MOST_SHOWN);
    debtors.truncate(MOST_SHOWN);
    Debts {
        total: debts.total,
        total_engaged: debts.total_engaged,
        debtor_count: debts.count,
        unaffiliated,
        top: debtors,
        clans: by_clan,
    }
}
