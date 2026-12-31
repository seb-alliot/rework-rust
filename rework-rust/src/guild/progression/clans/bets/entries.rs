//! Coming in a bet and getting out of it, until it starts. Everything is read again with
//! the bet held: since the message was shown, the points may be spent and the clan changed.
use runique::{
    prelude::*,
    sea_orm::{DatabaseTransaction, IntoActiveModel, TransactionTrait},
    translation::Lang,
};

use super::{
    ACTIVE, DECLINED, INVITED, JOINED, OPEN_TO_ALL, PENDING,
    betting::{Betting, Bettor},
    moved_points::{Moved, give_back, take},
    refunds::{Closing, give_all_back, tell},
    rules::{NotFunded, funded, next_stake},
    shown,
    whole_bet::{WholeBet, engaged},
    words::{Stopped, Words},
};
use base_bot::told::live_updates::{self, tell_pages};
use base_database::db::now;
use base_discord::server_content::server::Member;
use entities_games::{clan_bet as bet, clan_bet_participant as participant, clan_bet_side as side};
use guild_progression::clans::{accounts_of, debts};

/// The side aimed at by a click.
#[derive(Clone, Copy)]
pub enum Aimed {
    /// The one kept for the member.
    Invited,
    /// The first with a place left: they are all alike.
    Any,
    At(i32),
}

impl Aimed {
    /// As written in the button.
    pub fn read(written: &str) -> Option<Self> {
        match written {
            "" | "*" => Some(Self::Any),
            position => position.parse().ok().map(Self::At),
        }
    }

    fn side<'a>(self, whole: &'a WholeBet, accounts: &[String]) -> Option<&'a side::Model> {
        match self {
            Self::Invited => {
                let kept = whole.of_member(accounts)?;
                whole.sides.iter().find(|side| side.id == kept.side_id)
            }
            Self::Any => whole.sides.iter().find(|side| whole.has_room(side)),
            Self::At(position) => whole.sides.iter().find(|side| side.position == position),
        }
    }
}

fn as_column(amount: i64) -> i32 {
    i32::try_from(amount).unwrap_or(i32::MAX)
}

/// Writes the state the bet is in.
async fn pass_to(
    transaction: &DatabaseTransaction,
    whole: &mut WholeBet,
    status: &str,
) -> Result<(), DbErr> {
    whole.bet.status = status.to_string();
    bet::Entity::update_many()
        .set(bet::ActiveModel {
            status: Set(status.to_string()),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(bet::Column::Id.eq(whole.bet.id.as_str()))
        .exec(transaction)
        .await?;
    Ok(())
}

/// Starts the bet: those who didn't answer are no longer awaited.
pub(super) async fn start_held(
    transaction: &DatabaseTransaction,
    whole: &mut WholeBet,
) -> Result<(), DbErr> {
    participant::Entity::update_many()
        .set(participant::ActiveModel {
            status: Set(DECLINED.to_string()),
            ..Default::default()
        })
        .filter(participant::Column::BetId.eq(whole.bet.id.as_str()))
        .filter(participant::Column::Status.eq(INVITED))
        .exec(transaction)
        .await?;
    for one in &mut whole.participants {
        if one.status == INVITED {
            one.status = DECLINED.to_string();
        }
    }
    pass_to(transaction, whole, ACTIVE).await
}

/// Opens the sign-ups again, where a failure left them.
pub(super) async fn reopen_held(
    transaction: &DatabaseTransaction,
    whole: &mut WholeBet,
) -> Result<(), DbErr> {
    pass_to(transaction, whole, PENDING).await
}

/// Takes the stake of `bettor` and puts them on the side. What they have goes first, the
/// rest on credit where the server allows it.
pub(super) async fn put_in(
    transaction: &DatabaseTransaction,
    betting: &Betting,
    whole: &mut WholeBet,
    side: &side::Model,
    bettor: &Bettor,
    words: Words,
) -> Result<(participant::Model, Moved), Stopped> {
    let settings = betting.settings();
    let bet = &whole.bet;
    // Only the seats paid count: an invitation keeps one without having put anything in.
    let paid: Vec<i32> = whole.joined_on(side).iter().map(|one| one.stake).collect();
    let stake = next_stake(bet.stake, &bet.stake_mode, side.capacity, &paid);
    // The debt, then the points: the order the gains take them in.
    let owed = debts::open(transaction, &betting.data_id, &bettor.account, 0).await?;
    let points = betting.held_points(transaction, bettor).await?;
    let most_owed = settings
        .bet_allow_debt
        .then_some(i64::from(settings.bet_max_debt));
    let funding = funded(stake, points, owed, most_owed).map_err(|why| match why {
        NotFunded::TooMuchOwed => {
            let max = words.number(settings.bet_max_debt);
            words.refuse(
                "debt_cap",
                &[("current", &words.number(owed)), ("max", &max)],
            )
        }
        NotFunded::TooFewPoints => {
            let credit = words.say("no_debt_mode", &[]);
            let available = words.number(points);
            words.refuse(
                "stake_too_high",
                &[("available", &available), ("credit", &credit)],
            )
        }
    })?;
    let (moved, escrow) = take(transaction, bet, &bettor.clan_id, &bettor.account, funding).await?;

    let written = participant::ActiveModel {
        side_id: Set(side.id.clone()),
        user_id: Set(bettor.user_id.clone()),
        clan_id: Set(Some(bettor.clan_id.clone())),
        status: Set(JOINED.to_string()),
        stake: Set(as_column(stake)),
        escrow: Set(as_column(escrow)),
        debt: Set(as_column(funding.credit)),
        joined_at: Set(now()),
        ..Default::default()
    };
    // An invitation already holds the line: it is completed, a person has only one.
    let known = whole
        .participants
        .iter()
        .position(|one| one.user_key == bettor.account);
    let written = if let Some(place) = known {
        let known = whole.participants.remove(place);
        let id = known.id.clone();
        participant::ActiveModel {
            id: Set(id),
            ..written
        }
        .update(transaction)
        .await?
    } else {
        participant::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            bet_id: Set(bet.id.clone()),
            user_key: Set(bettor.account.clone()),
            ..written
        }
        .insert(transaction)
        .await?
    };
    whole.participants.push(written.clone());
    Ok((written, moved))
}

/// The bet, held, for as long as its sign-ups are open; `late` is said otherwise.
async fn held_open(
    transaction: &DatabaseTransaction,
    betting: &Betting,
    bet_id: &str,
    late: &str,
    words: Words,
) -> Result<WholeBet, Stopped> {
    let Betting {
        guild_id, data_id, ..
    } = betting;
    let whole = WholeBet::held(transaction, guild_id, data_id, bet_id).await?;
    let whole = whole.ok_or_else(|| words.stop("err_not_found", &[]))?;
    if whole.bet.status != PENDING {
        return Err(words.stop(late, &[]));
    }
    Ok(whole)
}

/// Puts `member` in the bet; gives what they are told.
pub async fn join(
    db: &ADb,
    betting: &Betting,
    bet_id: &str,
    aimed: Aimed,
    member: &Member,
    lang: Lang,
) -> Result<String, Stopped> {
    let words = Words(lang);
    let accounts = accounts_of(db, &betting.data_id, member.id()).await?;
    let transaction = db.begin().await?;
    let mut whole = held_open(&transaction, betting, bet_id, "err_closed_signup", words).await?;
    if whole.bet.expires_at <= now() {
        return Err(words.stop("err_signup_over", &[]));
    }
    let known = whole.of_member(&accounts);
    if known.is_some_and(|one| one.status == JOINED) {
        return Err(words.stop("err_already_in", &[]));
    }
    if known.is_none() && whole.bet.access != OPEN_TO_ALL {
        return Err(words.stop("err_invite_only", &[]));
    }
    let is_invited = known.is_some_and(|one| one.status == INVITED);
    if matches!(aimed, Aimed::Invited) && !is_invited {
        return Err(words.stop("err_not_your_challenge", &[]));
    }
    if betting.clans.is_empty() {
        return Err(words.refuse("err_clans_gone", &[]));
    }
    // The end of a season gives every stake back: one it missed is closed here, for its
    // points belong to a ranking nobody reads any more.
    if betting.season() != whole.bet.season {
        let returned = give_all_back(&transaction, &mut whole, Closing::BY_ITSELF).await?;
        transaction.commit().await?;
        tell(db, &whole, &returned);
        shown::show_closed(db, &whole, "thread_season_change").await;
        return Err(words.stop("err_season_changed", &[]));
    }
    let side = aimed.side(&whole, &accounts);
    let side = side
        .ok_or_else(|| words.refuse("err_side_gone", &[]))?
        .clone();
    if !whole.has_room(&side) && !is_invited {
        return Err(words.refuse("err_side_full", &[]));
    }
    let bettor = betting.bettor(db, member, words).await?;
    let most = betting.settings().bet_max_open_per_member;
    let open = betting
        .open_bets(&transaction, &accounts, Some(bet_id))
        .await?;
    if i64::try_from(open).is_ok_and(|open| open >= i64::from(most)) {
        let count = ToString::to_string(&most);
        return Err(words.refuse("too_many_open_short", &[("count", &count)]));
    }

    let (joined, moved) = put_in(&transaction, betting, &mut whole, &side, &bettor, words).await?;
    let starts = whole.is_complete();
    if starts {
        pass_to(&transaction, &mut whole, ACTIVE).await?;
    }
    transaction.commit().await?;
    moved.tell(db, &betting.guild_id);
    tell_pages(&betting.guild_id, live_updates::CLAN_BETS);
    shown::refresh(db, &whole).await;

    let note = if joined.debt > 0 {
        let amount = words.number(joined.debt);
        words.say("note_credit_join", &[("amount", &amount)])
    } else {
        String::new()
    };
    let stake = words.number(joined.stake);
    let mut said = words.say(
        "joined",
        &[("side", &side.label), ("stake", &stake), ("note", &note)],
    );
    if starts {
        said.push_str(&words.say("joined_started", &[]));
    }
    Ok(said)
}

/// Turns down the challenge. When nobody else may come, the bet ends and its author gets
/// their stake back.
pub async fn decline(
    db: &ADb,
    betting: &Betting,
    bet_id: &str,
    user_id: &str,
    lang: Lang,
) -> Result<String, Stopped> {
    let words = Words(lang);
    let accounts = accounts_of(db, &betting.data_id, user_id).await?;
    let transaction = db.begin().await?;
    let whole = WholeBet::held(&transaction, &betting.guild_id, &betting.data_id, bet_id).await?;
    let mut whole = whole.ok_or_else(|| words.stop("err_not_found", &[]))?;
    let place = whole
        .participants
        .iter()
        .position(|one| one.status == INVITED && accounts.contains(&one.user_key));
    let Some(place) = place else {
        return Err(words.stop("err_not_your_challenge", &[]));
    };
    if whole.bet.status != PENDING {
        return Err(words.stop("err_no_answer_needed", &[]));
    }
    let mut declined = whole.participants[place].clone().into_active_model();
    declined.status = Set(DECLINED.to_string());
    whole.participants[place] = declined.update(&transaction).await?;
    let returned = if whole.may_fill() {
        Vec::new()
    } else {
        let closing = Closing {
            status: DECLINED,
            by: None,
        };
        give_all_back(&transaction, &mut whole, closing).await?
    };
    transaction.commit().await?;
    if whole.bet.status == DECLINED {
        tell(db, &whole, &returned);
    } else {
        tell_pages(&betting.guild_id, live_updates::CLAN_BETS);
    }
    shown::refresh(db, &whole).await;
    Ok(words.say("declined", &[]))
}

/// Takes someone who isn't the author out, before the bet starts.
pub async fn leave(
    db: &ADb,
    betting: &Betting,
    bet_id: &str,
    user_id: &str,
    lang: Lang,
) -> Result<String, Stopped> {
    let words = Words(lang);
    let accounts = accounts_of(db, &betting.data_id, user_id).await?;
    let transaction = db.begin().await?;
    let mut whole = held_open(&transaction, betting, bet_id, "err_leave_late", words).await?;
    if whole.bet.author_id == user_id {
        return Err(words.stop("err_leave_author", &[]));
    }
    let place = whole
        .participants
        .iter()
        .position(|one| one.status == JOINED && accounts.contains(&one.user_key));
    let Some(place) = place else {
        return Err(words.stop("err_not_in", &[]));
    };
    let gone = whole.participants.remove(place);
    let returned = give_back(&transaction, &whole.bet, &gone).await?;
    participant::Entity::delete_by_id(gone.id.as_str())
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    if let Some(returned) = returned {
        returned.tell(db, &betting.guild_id);
    }
    tell_pages(&betting.guild_id, live_updates::CLAN_BETS);
    shown::refresh(db, &whole).await;
    let amount = words.number(engaged(&gone));
    Ok(words.say("left", &[("amount", &amount)]))
}

/// The bet, held, for its author alone while its sign-ups are open.
async fn held_by_author(
    transaction: &DatabaseTransaction,
    betting: &Betting,
    bet_id: &str,
    user_id: &str,
    not_theirs: &str,
    words: Words,
) -> Result<WholeBet, Stopped> {
    let Betting {
        guild_id, data_id, ..
    } = betting;
    let whole = WholeBet::held(transaction, guild_id, data_id, bet_id).await?;
    let whole = whole.ok_or_else(|| words.stop("err_not_found", &[]))?;
    if whole.bet.author_id != user_id {
        return Err(words.stop(not_theirs, &[]));
    }
    if whole.bet.status != PENDING {
        return Err(words.stop("err_started_or_closed", &[]));
    }
    Ok(whole)
}

/// The author takes the bet back: each one has their stake again.
pub async fn cancel(
    db: &ADb,
    betting: &Betting,
    bet_id: &str,
    user_id: &str,
    lang: Lang,
) -> Result<String, Stopped> {
    let words = Words(lang);
    let transaction = db.begin().await?;
    let not_theirs = "err_cancel_author";
    let mut whole =
        held_by_author(&transaction, betting, bet_id, user_id, not_theirs, words).await?;
    let closing = Closing {
        status: "CANCELLED",
        by: Some(user_id),
    };
    let returned = give_all_back(&transaction, &mut whole, closing).await?;
    transaction.commit().await?;
    tell(db, &whole, &returned);
    shown::show_closed(db, &whole, "withdrawn").await;
    Ok(words.say("withdrawn_done", &[]))
}

/// The author starts the bet without waiting for its date.
pub async fn start(
    db: &ADb,
    betting: &Betting,
    bet_id: &str,
    user_id: &str,
    lang: Lang,
) -> Result<String, Stopped> {
    let words = Words(lang);
    let transaction = db.begin().await?;
    let not_theirs = "err_start_author";
    let mut whole =
        held_by_author(&transaction, betting, bet_id, user_id, not_theirs, words).await?;
    if !whole.has_opposition() {
        return Err(words.stop("err_start_sides", &[]));
    }
    start_held(&transaction, &mut whole).await?;
    transaction.commit().await?;
    tell_pages(&betting.guild_id, live_updates::CLAN_BETS);
    shown::refresh(db, &whole).await;
    Ok(words.say("started", &[]))
}
