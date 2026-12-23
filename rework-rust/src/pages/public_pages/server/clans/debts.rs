//! What the members owe after bets they couldn't pay, by clan.
use runique::prelude::*;

use super::{
    amount,
    answer::{ClanDebts, Debtor, Debts, Found},
    color_or_usual,
};
use crate::pages::{
    dashboard::shared::translated_texts::{number, text, text_with},
    public_pages::server::Face,
};

#[derive(Serialize)]
pub struct DebtsTab {
    total: String,
    engaged: Option<String>,
    people: String,
    average: String,
    /// The figures are those of the search only.
    is_partial: bool,
    /// In place of the lists, when they are empty.
    nothing: Option<String>,
    clans: Vec<ClanRow>,
    unaffiliated: Vec<DebtorRow>,
}

#[derive(Serialize)]
struct ClanRow {
    name: String,
    color: String,
    count: String,
    total: String,
    engaged: Option<String>,
    debtors: Vec<DebtorRow>,
    more: Option<String>,
}

#[derive(Serialize)]
pub struct DebtorRow {
    face: Face,
    owed: String,
    engaged: Option<String>,
}

fn engaged(engaged: f64) -> Option<String> {
    (engaged > 0.0).then(|| {
        text_with(
            "clan_public_debt_engaged_hint",
            &[("amount", &amount(engaged))],
        )
    })
}

impl DebtorRow {
    pub fn of(debtor: &Debtor) -> Self {
        Self {
            face: debtor.person.face(),
            owed: format!("-{}", amount(debtor.amount)),
            engaged: engaged(debtor.engaged),
        }
    }
}

impl ClanRow {
    fn of(clan: &ClanDebts) -> Self {
        let more = clan.debtor_count - clan.debtors.len() as i64;
        let counted = |name: &str, count: i64| text_with(name, &[("n", &count.to_string())]);
        Self {
            name: clan.name.clone(),
            color: color_or_usual(clan.role_color.as_deref()),
            count: counted("clan_public_debt_debtors", clan.debtor_count),
            total: amount(clan.total_debt),
            engaged: engaged(clan.total_engaged),
            debtors: clan.debtors.iter().map(DebtorRow::of).collect(),
            more: (more > 0).then(|| counted("clan_public_more_results", more)),
        }
    }
}

/// The debtors the search found, by clan, the one that owes the most first.
fn by_clan(debtors: &[Debtor]) -> Vec<ClanDebts> {
    let mut clans: Vec<ClanDebts> = Vec::new();
    for debtor in debtors {
        let Some(id) = &debtor.clan_id else {
            continue;
        };
        let at = clans
            .iter()
            .position(|clan| clan.id == *id)
            .unwrap_or_else(|| {
                clans.push(ClanDebts {
                    id: id.clone(),
                    name: debtor.clan_name.clone().unwrap_or_else(|| id.clone()),
                    role_color: debtor.clan_color.clone(),
                    total_debt: 0.0,
                    total_engaged: 0.0,
                    debtor_count: 0,
                    debtors: Vec::new(),
                });
                clans.len() - 1
            });
        let clan = &mut clans[at];
        clan.total_debt += debtor.amount;
        clan.total_engaged += debtor.engaged;
        clan.debtor_count += 1;
        clan.debtors.push(debtor.clone());
    }
    clans.sort_by(|a, b| b.total_debt.total_cmp(&a.total_debt));
    clans
}

impl DebtsTab {
    pub fn of(debts: &Debts, found: Option<&Found>) -> Self {
        let Some(found) = found else {
            let totals = (debts.total, debts.total_engaged, debts.debtor_count);
            let nothing = (debts.debtor_count == 0).then(|| text("clan_public_debt_empty"));
            let unaffiliated: Vec<_> = debts.unaffiliated.iter().collect();
            return Self::written(totals, false, nothing, &debts.clans, &unaffiliated);
        };
        let debtors = &found.debts;
        let totals = (
            debtors.iter().map(|debtor| debtor.amount).sum(),
            debtors.iter().map(|debtor| debtor.engaged).sum(),
            debtors.len() as i64,
        );
        let nothing = debtors
            .is_empty()
            .then(|| text("clan_public_search_no_match"));
        let unaffiliated: Vec<_> = debtors
            .iter()
            .filter(|debtor| debtor.clan_id.is_none())
            .collect();
        Self::written(totals, true, nothing, &by_clan(debtors), &unaffiliated)
    }

    /// `totals`: what is owed, the part staked in open bets, by how many.
    fn written(
        (owed, staked, people): (f64, f64, i64),
        is_partial: bool,
        nothing: Option<String>,
        clans: &[ClanDebts],
        unaffiliated: &[&Debtor],
    ) -> Self {
        let average = if people > 0 {
            (owed / people as f64).round()
        } else {
            0.0
        };
        Self {
            total: amount(owed),
            engaged: engaged(staked),
            people: number(people),
            average: amount(average),
            is_partial,
            nothing,
            clans: clans.iter().map(ClanRow::of).collect(),
            unaffiliated: unaffiliated
                .iter()
                .map(|debtor| DebtorRow::of(debtor))
                .collect(),
        }
    }
}
