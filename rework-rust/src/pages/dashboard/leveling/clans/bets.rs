//! The bets in clan points: their rules, who owes points, and the last ones.
use runique::prelude::serde_json;
use runique::{http::request::Request as Page, prelude::*};

use super::{
    Places,
    answer::{Bet, BetSettings, Debt, Overview, Side, Wagers},
    version_of,
};
use guild_clans::{
    bets,
    formulaires::{ClansSettings, DebtClearing},
};
use guild_core::access::Own;
use pages_core::dashboard::shared::{
    answers::route_answers::read_answer,
    forms::form_choices::{Choice, with_missing_choices},
    page::member_visit::Visit,
    writing::translated_texts::{number, text, text_with},
};

#[derive(Serialize)]
pub struct BetsTab {
    form: ClansSettings,
    /// Its fields are in the windows of the debts.
    clearing: DebtClearing,
    /// Of the settings its form holds.
    version: String,
    /// The clans are stopped: no bet can be made.
    are_clans_stopped: bool,
    settings: BetSettings,
    channel_id: String,
    announcement_channel_id: String,
    channels: Vec<Choice>,
    reward_role_id: String,
    roles: Vec<Choice>,
    debts: Vec<DebtRow>,
    /// Said under a list the bot cut short; empty otherwise.
    more_debts: String,
    bets: Vec<BetRow>,
    more_bets: String,
}

#[derive(Serialize)]
struct DebtRow {
    user_id: String,
    name: String,
    amount: String,
    /// What of it is still staked, empty for none.
    engaged: String,
    /// Said in the window that clears it, when some of it is still staked.
    engaged_note: String,
    /// Nothing is owed for good: only the staked part can be cleared.
    is_all_engaged: bool,
}

#[derive(Serialize)]
struct BetRow {
    subject: String,
    status: String,
    tone: &'static str,
    sides: Vec<SideRow>,
    figures: String,
    /// What was staked on credit, empty for none.
    credit: String,
}

#[derive(Serialize)]
struct SideRow {
    won: bool,
    said: String,
}

pub async fn load(
    visit: &Visit,
    overview: &Overview,
    places: Places,
    roles: Vec<Choice>,
    request: &Page,
) -> BetsTab {
    let settings = overview.bets.clone();
    let wagers = read_answer::<Wagers>(bets::read(visit.engine(), Own(visit.member.clone()))).await;
    let (bets, debts, bet_count, debt_count) = wagers.map_or_else(
        || (Vec::new(), Vec::new(), 0, 0),
        |wagers| {
            let bet_count = wagers.bet_count.unwrap_or(wagers.bets.len() as i64);
            let debt_count = wagers.debt_count.unwrap_or(wagers.debts.len() as i64);
            (wagers.bets, wagers.debts, bet_count, debt_count)
        },
    );
    let kept_roles: Vec<Option<String>> = settings
        .bet_resolver_role_ids
        .iter()
        .cloned()
        .map(Some)
        .chain([settings.bet_season_reward_role_id.clone()])
        .collect();
    BetsTab {
        form: request.form(ClansSettings::NAME),
        clearing: request.form(DebtClearing::NAME),
        version: version_of(&serde_json::to_value(&settings).unwrap_or_default()),
        are_clans_stopped: !overview.clans_enabled,
        channel_id: settings.bet_channel_id.clone().unwrap_or_default(),
        announcement_channel_id: settings
            .bet_announcement_channel_id
            .clone()
            .unwrap_or_default(),
        channels: with_missing_choices(
            places.all,
            &[
                &settings.bet_channel_id,
                &settings.bet_announcement_channel_id,
            ],
            "#",
        ),
        reward_role_id: settings
            .bet_season_reward_role_id
            .clone()
            .unwrap_or_default(),
        roles: with_missing_choices(roles, &kept_roles.iter().collect::<Vec<_>>(), "@"),
        more_debts: cut_short(debts.len(), debt_count),
        debts: debts.iter().map(debt_row).collect(),
        more_bets: cut_short(bets.len(), bet_count),
        bets: bets.iter().map(bet_row).collect(),
        settings,
    }
}

/// `50 affichés sur 212.` when the bot holds more than it listed.
fn cut_short(shown: usize, total: i64) -> String {
    if total > shown as i64 {
        text_with(
            "clan_bets_list_truncated",
            &[("shown", &shown.to_string()), ("total", &total.to_string())],
        )
    } else {
        String::new()
    }
}

fn points(amount: i64) -> String {
    format!("{} pts", number(amount))
}

fn debt_row(debt: &Debt) -> DebtRow {
    let engaged = number(debt.engaged);
    let has_engaged = debt.engaged > 0;
    let said = |name: &str| {
        if has_engaged {
            text_with(name, &[("amount", &engaged)])
        } else {
            String::new()
        }
    };
    DebtRow {
        user_id: debt.user_id.clone(),
        name: debt
            .display_name
            .clone()
            .unwrap_or_else(|| debt.user_id.clone()),
        amount: points(debt.amount),
        engaged: said("clan_bets_debt_engaged_hint"),
        engaged_note: said("clan_bets_debt_clear_engaged_note"),
        is_all_engaged: debt.firm <= 0,
    }
}

fn bet_row(bet: &Bet) -> BetRow {
    let (status, tone) = match bet.status.as_str() {
        "PENDING" => ("clan_bet_status_pending", "warning"),
        "LOCKED" => ("clan_bet_status_locked", "warning"),
        "ACTIVE" => ("clan_bet_status_active", "primary"),
        "RESOLVED" => ("clan_bet_status_resolved", "success"),
        "REFUNDED" => ("clan_bet_status_refunded", "neutral"),
        "DECLINED" => ("clan_bet_status_declined", "neutral"),
        "CANCELLED" => ("clan_bet_status_cancelled", "neutral"),
        "EXPIRED" => ("clan_bet_status_expired", "neutral"),
        _ => ("", "neutral"),
    };
    BetRow {
        subject: bet.subject.clone(),
        status: if status.is_empty() {
            bet.status.clone()
        } else {
            text(status)
        },
        tone,
        sides: bet.sides.iter().map(side_row).collect(),
        figures: text_with(
            "clan_bets_history_line",
            &[
                ("stake", &number(bet.stake)),
                ("pot", &number(bet.pot)),
                ("season", &bet.season.to_string()),
            ],
        ),
        credit: if bet.credit_used > 0 {
            text_with(
                "clan_bets_history_credit",
                &[("amount", &number(bet.credit_used))],
            )
        } else {
            String::new()
        },
    }
}

/// `Rouges (2/3) · Ana (Lions), Bo`.
fn side_row(side: &Side) -> SideRow {
    let places = side
        .capacity
        .filter(|capacity| *capacity != 0)
        .map(|capacity| format!(" ({}/{capacity})", side.members.len()))
        .unwrap_or_default();
    let members = if side.members.is_empty() {
        "-".to_string()
    } else {
        side.members
            .iter()
            .map(|member| {
                let name = member.display_name.as_deref().unwrap_or(&member.user_id);
                match &member.clan_name {
                    Some(clan) if !clan.is_empty() => format!("{name} ({clan})"),
                    _ => name.to_string(),
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    SideRow {
        won: side.won,
        said: format!("{}{places} · {members}", side.label),
    }
}
