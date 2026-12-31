//! The end of a bet with a winner: the side named shares the pot. The menu of the referees,
//! the tournaments and the tools of the assistants all come through here.
use runique::{
    prelude::*,
    sea_orm::{DatabaseTransaction, TransactionTrait},
    translation::Lang,
};

use super::{
    ACTIVE, PENDING, RESOLVED,
    card::Shown,
    entries::start_held,
    moved_points::{Moved, pay},
    refunds::{Closing, call_off},
    rules::shares,
    shown,
    whole_bet::{WholeBet, engaged},
    words::{Stopped, Words},
};
use base_bot::told::{
    business_events::{BetLoser, BetWinner, BusinessEvent, announce},
    live_updates::{self, tell_pages},
};
use base_database::db::now;
use base_discord::{
    requests::messages::{
        components::{Button, Component, Style},
        menus::{Asked, Choice, Menu},
    },
    server_content::emojis::PartialEmoji,
};
use base_writing::sent_values::cut_text;
use entities_games::{clan_bet as bet, clan_bet_participant as participant, clan_bet_side as side};

const LONGEST_CHOICE: usize = 100;

/// The side that wins, by its place or by its name.
#[derive(Clone, Copy)]
pub enum Winning<'a> {
    At(i32),
    Named(&'a str),
}

impl Winning<'_> {
    fn among(self, whole: &WholeBet) -> Option<&side::Model> {
        let mut sides = whole.sides.iter();
        match self {
            Self::At(position) => sides.find(|side| side.position == position),
            Self::Named(name) => {
                let name = name.trim().to_lowercase();
                sides.find(|side| side.label.to_lowercase() == name)
            }
        }
    }
}

/// Pays the pot to the members of the side, and writes what really arrived: a theoretical
/// gain would show, and rank, points nobody received.
async fn pay_out(
    transaction: &DatabaseTransaction,
    whole: &mut WholeBet,
    winning: &side::Model,
    by: Option<&str>,
) -> Result<Vec<Moved>, DbErr> {
    let pot = whole.pot();
    let winners = whole.joined_on(winning);
    let staked: Vec<i64> = winners.iter().map(|one| engaged(one)).collect();
    let mut due: Vec<(String, i64)> = winners
        .iter()
        .map(|one| one.id.clone())
        .zip(shares(pot, &staked))
        .collect();
    // Always in the same order: two bets paid at once never wait for each other.
    let key_of = |id: &str| {
        let mut everyone = whole.participants.iter();
        everyone
            .find(|one| one.id == id)
            .map(|one| one.user_key.clone())
    };
    due.sort_by_cached_key(|(id, _)| key_of(id));
    let mut paid = Vec::new();
    for (id, due) in due {
        let Some(place) = whole.participants.iter().position(|one| one.id == id) else {
            continue;
        };
        let arrived = pay(transaction, &whole.bet, &whole.participants[place], due).await?;
        let Some((moved, received, repaid)) = arrived else {
            continue;
        };
        if received < due {
            let bet_id = &whole.bet.id;
            tracing::warn!(bet_id, received, due, "gain d'un pari rogné");
        }
        let winner = &mut whole.participants[place];
        winner.payout = i32::try_from(received).unwrap_or(i32::MAX);
        winner.debt_repaid = i32::try_from(repaid).unwrap_or(i32::MAX);
        participant::Entity::update_many()
            .set(participant::ActiveModel {
                payout: Set(winner.payout),
                debt_repaid: Set(winner.debt_repaid),
                ..Default::default()
            })
            .filter(participant::Column::Id.eq(id))
            .exec(transaction)
            .await?;
        paid.push(moved);
    }
    let closed_at = now();
    let bet = &mut whole.bet;
    bet.status = RESOLVED.to_string();
    bet.winning_side_id = Some(winning.id.clone());
    bet.resolved_by_id = by.map(str::to_string);
    bet.resolved_at = Some(closed_at);
    bet::Entity::update_many()
        .set(bet::ActiveModel {
            status: Set(bet.status.clone()),
            winning_side_id: Set(bet.winning_side_id.clone()),
            resolved_by_id: Set(bet.resolved_by_id.clone()),
            resolved_at: Set(bet.resolved_at),
            updated_at: Set(closed_at),
            ..Default::default()
        })
        .filter(bet::Column::Id.eq(bet.id.as_str()))
        .exec(transaction)
        .await?;
    Ok(paid)
}

fn tell(db: &ADb, whole: &WholeBet, winning: &side::Model, paid: &[Moved]) {
    let guild_id = whole.guild_id.as_str();
    for one in paid {
        one.tell(db, guild_id);
    }
    tell_pages(guild_id, live_updates::CLAN_BETS);
    let (winners, losers): (Vec<_>, Vec<_>) = whole
        .joined()
        .into_iter()
        .partition(|one| one.side_id == winning.id);
    let winners = winners.iter().map(|one| BetWinner {
        user_id: one.user_id.clone(),
        net_gain: i64::from(one.payout) - engaged(one),
    });
    let losers = losers.iter().map(|one| BetLoser {
        user_id: one.user_id.clone(),
        lost: engaged(one),
    });
    let bet = &whole.bet;
    let event = BusinessEvent::BetResolved {
        bet_id: bet.id.clone(),
        subject: bet.subject.clone(),
        season: i64::from(bet.season),
        shape: bet.shape.clone(),
        pot: whole.pot(),
        winning_side_label: winning.label.clone(),
        winners: winners.collect(),
        losers: losers.collect(),
        resolved_by_id: bet.resolved_by_id.clone(),
    };
    announce(guild_id, &event);
}

/// Where a bet is.
#[derive(Clone, Copy)]
pub struct Place<'a> {
    /// The server on Discord.
    pub guild_id: &'a str,
    /// The one its bets are kept under.
    pub data_id: &'a str,
    pub bet_id: &'a str,
}

/// Names the winning side of a bet under way, pays it and says it on Discord. `by` is
/// `None` when nobody decided: a tournament, an assistant.
pub async fn settle(
    db: &ADb,
    place: Place<'_>,
    winning: Winning<'_>,
    by: Option<&str>,
    lang: Lang,
) -> Result<WholeBet, Stopped> {
    let words = Words(lang);
    let transaction = db.begin().await?;
    let whole = WholeBet::held(&transaction, place.guild_id, place.data_id, place.bet_id).await?;
    let mut whole = whole.ok_or_else(|| words.stop("settle_not_found", &[]))?;
    if whole.bet.status != ACTIVE {
        let status = [("status", whole.bet.status.as_str())];
        return Err(words.stop("settle_not_active", &status));
    }
    let Some(side) = winning.among(&whole).cloned() else {
        let known = whole.sides.iter();
        let known = known.map(|side| format!("{}: {}", side.position, side.label));
        let known = known.collect::<Vec<_>>().join(", ");
        return Err(words.stop("settle_unknown_side", &[("sides", &known)]));
    };
    if whole.joined_on(&side).is_empty() {
        return Err(words.stop("settle_empty_side", &[("side", &side.label)]));
    }
    let paid = pay_out(&transaction, &mut whole, &side, by).await?;
    transaction.commit().await?;
    tell(db, &whole, &side, &paid);
    shown::show_settled(db, &whole, None).await;
    Ok(whole)
}

/// Calls off a bet whatever its state and gives the stakes back; its thread ends on the
/// text `verdict`.
pub async fn void(
    db: &ADb,
    place: Place<'_>,
    by: Option<&str>,
    verdict: &str,
    lang: Lang,
) -> Result<WholeBet, Stopped> {
    let words = Words(lang);
    let closing = Closing {
        by,
        ..Closing::BY_ITSELF
    };
    let Place {
        guild_id,
        data_id,
        bet_id,
    } = place;
    let Some(whole) = call_off(db, guild_id, data_id, bet_id, closing).await? else {
        let known = WholeBet::read(db, guild_id, data_id, bet_id).await?;
        let known = known.ok_or_else(|| words.stop("settle_not_found", &[]))?;
        let status = [("status", known.bet.status.as_str())];
        return Err(words.stop("void_closed", &status));
    };
    shown::show_settled(db, &whole, Some(verdict)).await;
    Ok(whole)
}

/// Settles predictions once the outcome is known, their sign-ups closed first. Without an
/// opponent, or without anyone on the winning side, nobody lost: the stakes go back.
pub async fn settle_predictions(
    db: &ADb,
    place: Place<'_>,
    position: i32,
    lang: Lang,
) -> Result<(), DbErr> {
    let transaction = db.begin().await?;
    let whole = WholeBet::held(&transaction, place.guild_id, place.data_id, place.bet_id).await?;
    let is_open = |whole: &WholeBet| matches!(whole.bet.status.as_str(), PENDING | ACTIVE);
    let Some(mut whole) = whole.filter(is_open) else {
        return Ok(());
    };
    let winning = Winning::At(position).among(&whole).cloned();
    let winning = winning.filter(|side| !whole.joined_on(side).is_empty());
    let Some(winning) = winning.filter(|_| whole.has_opposition()) else {
        transaction.rollback().await?;
        return match void(db, place, None, "refunded", lang).await {
            Err(Stopped::Database(error)) => Err(error),
            _ => Ok(()),
        };
    };
    if whole.bet.status == PENDING {
        start_held(&transaction, &mut whole).await?;
    }
    let paid = pay_out(&transaction, &mut whole, &winning, None).await?;
    transaction.commit().await?;
    tell(db, &whole, &winning, &paid);
    shown::show_settled(db, &whole, None).await;
    Ok(())
}

/// A question asked in private: its text and what answers it.
pub struct Question {
    pub text: String,
    pub parts: Vec<Component>,
}

/// Asks which side won, among those someone is on.
pub fn ask_winner(whole: &WholeBet, lang: Lang) -> Result<Question, Stopped> {
    let words = Words(lang);
    let bet = &whole.bet;
    if bet.status != ACTIVE {
        return Err(words.stop("err_not_active", &[]));
    }
    let pot = whole.pot();
    let choices = whole.sides.iter().filter_map(|side| {
        let count = whole.joined_on(side).len();
        let each = pot / i64::try_from(count).ok().filter(|count| *count > 0)?;
        let count = ToString::to_string(&count);
        let amount = words.number(each);
        let told = words.say("winner_option", &[("count", &count), ("amount", &amount)]);
        Some(Choice {
            label: cut_text(&side.label, LONGEST_CHOICE).to_string(),
            value: ToString::to_string(&side.position),
            description: Some(cut_text(&told, LONGEST_CHOICE).to_string()),
            emoji: PartialEmoji::written("🏆"),
            is_chosen: false,
        })
    });
    let asked = Asked::one(
        format!("bet:winner:{}", bet.id),
        words.say("winner_placeholder", &[]),
    );
    let pot = words.number(pot);
    let text = [("subject", bet.subject.as_str()), ("pot", pot.as_str())];
    Ok(Question {
        text: words.say("winner_prompt", &text),
        parts: vec![Component::menu(Menu::of_choices(asked, choices.collect()))],
    })
}

/// Asks to confirm that the bet is called off: it can't be undone, and the button is under
/// the eyes of the whole channel.
pub fn ask_void(whole: &WholeBet, lang: Lang) -> Result<Question, Stopped> {
    let words = Words(lang);
    let bet = &whole.bet;
    if bet.status != ACTIVE && bet.status != PENDING {
        return Err(words.stop("err_already_closed", &[]));
    }
    let pot = words.number(whole.pot());
    let text = [("subject", bet.subject.as_str()), ("pot", pot.as_str())];
    let confirm = Button::new(
        Style::Danger,
        format!("bet:voidok:{}", bet.id),
        words.say("btn_void_confirm", &[]),
    );
    Ok(Question {
        text: words.say("void_prompt", &text),
        parts: vec![Component::buttons(vec![confirm.with_emoji("↩️")])],
    })
}

/// Asks which side to join, beyond two of them.
pub async fn ask_side(db: &ADb, whole: &WholeBet, lang: Lang) -> Result<Question, Stopped> {
    let words = Words(lang);
    if whole.bet.status != PENDING {
        return Err(words.stop("err_closed_signup", &[]));
    }
    Ok(Question {
        text: words.say("pick_side", &[]),
        parts: Shown::of(db, whole, lang).await?.rows_of_sides(),
    })
}
