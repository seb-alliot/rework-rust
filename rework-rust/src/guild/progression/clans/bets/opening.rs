//! Opening a bet: a challenge to someone or to all, a pool, teams, and the predictions on
//! what another module will settle. The author pays as they open it: a bet they couldn't
//! afford would bring opponents to a stake that doesn't exist.
use runique::{
    chrono::TimeDelta,
    prelude::*,
    sea_orm::{DatabaseTransaction, TransactionTrait},
    translation::Lang,
};

use super::{
    INVITED, OPEN_TO_ALL, PENDING, POOL,
    betting::{Betting, Bettor},
    card::Shown,
    entries::put_in,
    moved_points::Moved,
    refunds::give_stakes_back,
    rules::{BadSides, FEWEST_PLACES, LONGEST_SUBJECT, SideSpec, sides_of, subject_of},
    whole_bet::WholeBet,
    words::{Stopped, Words},
};
use base_bot::told::live_updates::{self, tell_pages};
use base_database::db::now;
use base_discord::{
    requests::messages::{self, Mentions},
    server_content::{
        channels::to_write_in,
        server::{self, Member, kind},
        threads::{self, NewThread},
    },
};
use base_writing::sent_values::{cut_text, length};
use entities_games::{clan_bet as bet, clan_bet_participant as participant, clan_bet_side as side};
use guild_core::language::spoken_on;

const LONGEST_THREAD_NAME: usize = 100;
const DAY_IN_MINUTES: u32 = 1440;
const TARGETED: &str = "TARGETED";
const BY_MEMBER: &str = "PER_MEMBER";

/// Who is challenged.
pub struct Opponent {
    pub user_id: String,
    pub is_bot: bool,
}

pub enum Shape<'a> {
    /// Against someone, or against the first who comes.
    Duel(Option<Opponent>),
    /// Each one for themselves, for that many places.
    Pool(i64),
    /// The sides, as typed.
    Teams(&'a str),
}

/// A bet as its author asks for it.
pub struct Asked<'a> {
    pub shape: Shape<'a>,
    pub subject: &'a str,
    pub stake: i64,
    /// Where the command was typed.
    pub channel_id: &'a str,
}

/// A bet about to be written.
struct Draft {
    shape: &'static str,
    access: &'static str,
    stake_mode: String,
    channel_id: String,
    author_id: String,
    subject: String,
    stake: i32,
    sides: Vec<SideSpec>,
}

/// The channel `channel_id` when a bet can be posted there, with its thread.
async fn channel_for_bets(guild_id: &str, channel_id: &str) -> Option<String> {
    let found = match to_write_in(guild_id, channel_id).await {
        Ok(found) => found?,
        Err(error) => {
            tracing::warn!(%error, guild_id, channel_id, "salon des paris non lu");
            return None;
        }
    };
    matches!(found.kind, kind::TEXT | kind::ANNOUNCEMENT).then_some(found.id)
}

impl Betting {
    /// The channel the server keeps for its bets; nothing says where they go without one.
    async fn chosen_channel(&self) -> Option<String> {
        let settings = self.settings();
        let chosen = settings.bet_channel_id.filter(|id| !id.is_empty())?;
        channel_for_bets(&self.guild_id, chosen).await
    }

    fn checked_stake(&self, stake: i64, words: Words) -> Result<i32, Stopped> {
        let settings = self.settings();
        let (least, most) = (settings.bet_min_stake, settings.bet_max_stake);
        if stake < i64::from(least) {
            return Err(words.refuse("stake_min", &[("min", &words.number(least))]));
        }
        match i32::try_from(stake) {
            Ok(stake) if stake <= most => Ok(stake),
            _ => Err(words.refuse("stake_max", &[("max", &words.number(most))])),
        }
    }

    /// The sides of a pool or of teams.
    fn sides(&self, shape: &Shape<'_>, words: Words) -> Result<Vec<SideSpec>, Stopped> {
        let settings = self.settings();
        let most_places = settings.bet_max_participants;
        let typed = match shape {
            Shape::Duel(_) => return Ok(Vec::new()),
            Shape::Pool(places) => {
                if !(FEWEST_PLACES..=i64::from(most_places)).contains(places) {
                    let least = ToString::to_string(&FEWEST_PLACES);
                    let most = ToString::to_string(&most_places);
                    let limits = [("min", least.as_str()), ("max", most.as_str())];
                    return Err(words.refuse("err_pool_size", &limits));
                }
                let seats = (1..=*places).map(|number| {
                    let number = ToString::to_string(&number);
                    let label = words.say("side_seat", &[("number", &number)]);
                    SideSpec::new(&label, Some(1))
                });
                return Ok(seats.collect());
            }
            Shape::Teams(typed) => typed,
        };
        let most_sides = settings.bet_max_sides;
        sides_of(typed, most_sides, most_places, settings.bet_stake_mode).map_err(|why| {
            let (name, most) = match why {
                BadSides::TooFew => ("sides_too_few", 0),
                BadSides::TooMany => ("sides_too_many", most_sides),
                BadSides::SameName => ("sides_duplicate", 0),
                BadSides::NoCapacity => ("sides_capacity", 0),
                BadSides::TooManyPlaces => ("sides_over_capacity", most_places),
                BadSides::Unreadable => ("sides_invalid", 0),
            };
            words.refuse(name, &[("max", &ToString::to_string(&most))])
        })
    }

    /// The member challenged, on the server and in a clan, who isn't the author under
    /// another account: the stakes would come from one purse and go back to it.
    async fn opponent(
        &self,
        db: &ADb,
        author: &Bettor,
        opponent: &Opponent,
        words: Words,
    ) -> Result<(String, Bettor), Stopped> {
        if opponent.is_bot {
            return Err(words.refuse("err_vs_bot", &[]));
        }
        if opponent.user_id == author.user_id {
            return Err(words.refuse("err_vs_self", &[]));
        }
        let found = server::member(&self.guild_id, &opponent.user_id).await;
        let found = found.unwrap_or_else(|error| {
            tracing::warn!(%error, "adversaire d'un pari non lu");
            Arc::new(None)
        });
        let Some(member) = found.as_ref() else {
            return Err(words.refuse("err_both_members", &[]));
        };
        let bettor = self.bettor(db, member, words).await?;
        if bettor.account == author.account {
            return Err(words.refuse("err_vs_linked", &[]));
        }
        Ok((member.shown_name().to_string(), bettor))
    }
}

impl Draft {
    /// Writes the bet and its sides.
    async fn write(
        self,
        transaction: &DatabaseTransaction,
        betting: &Betting,
    ) -> Result<WholeBet, DbErr> {
        let hours = betting.settings().bet_accept_window_hours;
        let bet = bet::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(betting.data_id.clone()),
            channel_id: Set(self.channel_id),
            author_id: Set(self.author_id),
            shape: Set(self.shape.to_string()),
            access: Set(self.access.to_string()),
            stake_mode: Set(self.stake_mode),
            subject: Set(self.subject),
            stake: Set(self.stake),
            season: Set(betting.season()),
            status: Set(PENDING.to_string()),
            expires_at: Set(now() + TimeDelta::hours(i64::from(hours))),
            ..Default::default()
        }
        .insert(transaction)
        .await?;
        let sides = (0..)
            .zip(self.sides)
            .map(|(position, side)| side::ActiveModel {
                id: Set(Uuid::now_v7().to_string()),
                bet_id: Set(bet.id.clone()),
                position: Set(position),
                label: Set(side.label),
                capacity: Set(side.capacity),
            });
        side::Entity::insert_many(sides)
            .exec_without_returning(transaction)
            .await?;
        WholeBet::around(transaction, &betting.guild_id, bet).await
    }
}

/// Opens the bet `author` asks for; gives what they are told.
pub async fn open(
    db: &ADb,
    betting: &Betting,
    asked: Asked<'_>,
    author: &Member,
    lang: Lang,
) -> Result<String, Stopped> {
    let words = Words(lang);
    let settings = betting.settings();
    match asked.shape {
        Shape::Pool(_) if !settings.bet_allow_pool => {
            return Err(words.stop("err_pool_off", &[]));
        }
        Shape::Teams(_) if !settings.bet_allow_teams => {
            return Err(words.stop("err_teams_off", &[]));
        }
        _ => {}
    }
    let stake = betting.checked_stake(asked.stake, words)?;
    let subject = subject_of(asked.subject);
    if subject.is_empty() {
        return Err(words.stop("err_subject_empty", &[]));
    }
    if length(&subject) > LONGEST_SUBJECT {
        let max = ToString::to_string(&LONGEST_SUBJECT);
        return Err(words.stop("err_subject_long", &[("max", &max)]));
    }
    // Without a channel kept for them, the bet appears where it was asked for.
    let channel_id = match betting.chosen_channel().await {
        Some(chosen) if chosen != asked.channel_id => {
            let channel = format!("<#{chosen}>");
            return Err(words.stop("err_wrong_channel", &[("channel", &channel)]));
        }
        Some(chosen) => chosen,
        None => channel_for_bets(&betting.guild_id, asked.channel_id)
            .await
            .ok_or_else(|| words.stop("err_no_channel", &[]))?,
    };
    if betting.clans.is_empty() {
        return Err(words.stop("err_no_clans", &[]));
    }
    let bettor = betting.bettor(db, author, words).await?;
    let most = settings.bet_max_open_per_member;
    let open = betting.open_bets(db, &bettor.accounts, None).await?;
    if i64::try_from(open).is_ok_and(|open| open >= i64::from(most)) {
        let count = ToString::to_string(&most);
        return Err(words.stop("err_too_many_open", &[("count", &count)]));
    }

    let mut sides = betting.sides(&asked.shape, words)?;
    let mut invited = None;
    let shape = match &asked.shape {
        Shape::Pool(_) => POOL,
        Shape::Teams(_) => "TEAMS",
        Shape::Duel(opponent) => {
            sides.push(SideSpec::new(author.shown_name(), Some(1)));
            if let Some(opponent) = opponent {
                let (name, theirs) = betting.opponent(db, &bettor, opponent, words).await?;
                sides.push(SideSpec::new(&name, Some(1)));
                invited = Some(theirs);
            } else if settings.bet_allow_open {
                sides.push(SideSpec::new(&words.say("side_challenger", &[]), Some(1)));
            } else {
                return Err(words.refuse("err_need_opponent", &[]));
            }
            "DUEL"
        }
    };
    let draft = Draft {
        shape,
        access: if invited.is_some() {
            TARGETED
        } else {
            OPEN_TO_ALL
        },
        stake_mode: settings.bet_stake_mode.to_string(),
        channel_id,
        author_id: bettor.user_id.clone(),
        subject,
        stake,
        sides,
    };
    let (mut whole, joined, moved) =
        write_with_author(db, betting, draft, &bettor, invited.as_ref(), words).await?;
    moved.tell(db, &betting.guild_id);

    let user = format!("<@{}>", bettor.user_id);
    let (heading, called) = match &invited {
        Some(invited) => {
            let mentions = format!("<@{}>", invited.user_id);
            let names = [("mentions", mentions.as_str()), ("user", user.as_str())];
            (
                words.say("challenge", &names),
                Some(invited.user_id.clone()),
            )
        }
        None => (words.say("open_call", &[("user", &user)]), None),
    };
    let called = called.into_iter().chain([bettor.user_id.clone()]).collect();
    if !publish(db, &mut whole, heading, called, lang).await? {
        take_back(db, betting, &whole).await?;
        return Err(words.stop("err_publish", &[]));
    }
    let note = if joined.debt > 0 {
        let amount = words.number(joined.debt);
        words.say("note_credit", &[("amount", &amount)])
    } else {
        String::new()
    };
    let stake = words.number(joined.stake);
    let told = [
        ("id", whole.bet.id.as_str()),
        ("stake", stake.as_str()),
        ("note", note.as_str()),
    ];
    Ok(words.say("opened", &told))
}

/// Writes the bet with its author in, and a seat kept for who is challenged. A stake that
/// can't be paid leaves nothing behind.
async fn write_with_author(
    db: &ADb,
    betting: &Betting,
    draft: Draft,
    author: &Bettor,
    invited: Option<&Bettor>,
    words: Words,
) -> Result<(WholeBet, participant::Model, Moved), Stopped> {
    let transaction = db.begin().await?;
    let mut whole = draft.write(&transaction, betting).await?;
    let first = whole.sides.first().cloned();
    let first = first.ok_or_else(|| words.stop("err_prepare", &[]))?;
    let (joined, moved) = put_in(&transaction, betting, &mut whole, &first, author, words).await?;
    if let (Some(invited), Some(side)) = (invited, whole.sides.last()) {
        let kept = participant::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            bet_id: Set(whole.bet.id.clone()),
            side_id: Set(side.id.clone()),
            user_id: Set(invited.user_id.clone()),
            user_key: Set(invited.account.clone()),
            status: Set(INVITED.to_string()),
            ..Default::default()
        }
        .insert(&transaction)
        .await?;
        whole.participants.push(kept);
    }
    transaction.commit().await?;
    Ok((whole, joined, moved))
}

/// Posts the bet and opens its thread; `false` when Discord doesn't take the message.
async fn publish(
    db: &ADb,
    whole: &mut WholeBet,
    heading: String,
    called: Vec<String>,
    lang: Lang,
) -> Result<bool, DbErr> {
    let words = Words(lang);
    let notified = Mentions::Only {
        users: called,
        roles: Vec::new(),
    };
    let message = Shown::of(db, whole, lang).await?.message(Some(heading));
    let bet = &mut whole.bet;
    let bet_id = bet.id.clone();
    let message_id = match messages::post(&bet.channel_id, &message.notifying(notified)).await {
        Ok(message_id) => message_id,
        Err(error) => {
            tracing::error!(%error, bet_id, "pari non publié");
            return Ok(false);
        }
    };
    let name = words.say("thread_name", &[("subject", &bet.subject)]);
    let thread = NewThread {
        name: cut_text(&name, LONGEST_THREAD_NAME),
        minutes_before_archive: Some(DAY_IN_MINUTES),
        ..NewThread::default()
    };
    let reason = words.say("thread_reason", &[]);
    let opened = threads::open_on(&bet.channel_id, &message_id, &thread, &reason).await;
    let thread_id = opened
        .inspect_err(|error| tracing::warn!(%error, bet_id, "fil du pari non créé"))
        .ok();
    let written = bet::Entity::update_many()
        .set(bet::ActiveModel {
            message_id: Set(Some(message_id.clone())),
            thread_id: Set(thread_id.clone()),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(bet::Column::Id.eq(bet_id.as_str()))
        .exec(db)
        .await;
    if let Err(error) = written {
        tracing::error!(%error, bet_id, "message du pari non retenu");
        if let Err(error) = messages::remove(&bet.channel_id, &message_id, "").await {
            tracing::warn!(%error, bet_id, "annonce d'un pari abandonné non supprimée");
        }
        return Ok(false);
    }
    bet.message_id = Some(message_id);
    bet.thread_id = thread_id;
    tell_pages(&whole.guild_id, live_updates::CLAN_BETS);
    Ok(true)
}

/// Removes a bet nobody can see: it has no button to be joined by.
async fn take_back(db: &ADb, betting: &Betting, whole: &WholeBet) -> Result<(), DbErr> {
    let transaction = db.begin().await?;
    let returned = give_stakes_back(&transaction, whole).await?;
    bet::Entity::delete_by_id(whole.bet.id.as_str())
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    for one in &returned {
        one.tell(db, &betting.guild_id);
    }
    tell_pages(&betting.guild_id, live_updates::CLAN_BETS);
    Ok(())
}

/// Predictions on what another module settles: a side for each outcome.
pub struct Predictions<'a> {
    /// Where they go when the server keeps no channel for its bets.
    pub channel_id: Option<&'a str>,
    pub opened_by: &'a str,
    pub subject: &'a str,
    pub sides: Vec<String>,
}

/// Why they don't open, as the tournaments name it.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum NoPredictions {
    Disabled,
    Sides,
    NoChannel,
    PublishFailed,
}

/// Opens predictions for all, without a limit of places, at the least stake of the server.
/// Who opens them stakes nothing, and may close the sign-ups early as their author.
pub async fn open_predictions(
    db: &ADb,
    guild_id: &str,
    asked: Predictions<'_>,
) -> Result<Result<bet::Model, NoPredictions>, DbErr> {
    let betting = Betting::of_server(db, guild_id).await?;
    let Some(betting) = betting.filter(|betting| !betting.clans.is_empty()) else {
        return Ok(Err(NoPredictions::Disabled));
    };
    let settings = betting.settings();
    let most = usize::try_from(settings.bet_max_sides).unwrap_or(0);
    if !(2..=most).contains(&asked.sides.len()) {
        return Ok(Err(NoPredictions::Sides));
    }
    let channel_id = match (betting.chosen_channel().await, asked.channel_id) {
        (Some(chosen), _) => Some(chosen),
        (None, Some(other)) => channel_for_bets(guild_id, other).await,
        (None, None) => None,
    };
    let Some(channel_id) = channel_id else {
        return Ok(Err(NoPredictions::NoChannel));
    };
    let draft = Draft {
        shape: "TEAMS",
        access: OPEN_TO_ALL,
        // Without a number of places, the share of a side can't be worked out.
        stake_mode: BY_MEMBER.to_string(),
        channel_id,
        author_id: asked.opened_by.to_string(),
        subject: cut_text(asked.subject, LONGEST_SUBJECT).to_string(),
        stake: settings.bet_min_stake,
        sides: asked
            .sides
            .iter()
            .map(|label| SideSpec::new(label, None))
            .collect(),
    };
    let transaction = db.begin().await?;
    let mut whole = draft.write(&transaction, &betting).await?;
    transaction.commit().await?;
    let lang = spoken_on(db, guild_id).await;
    let user = format!("<@{}>", asked.opened_by);
    let heading = Words(lang).say("predictions_open", &[("user", &user)]);
    let called = vec![asked.opened_by.to_string()];
    if !publish(db, &mut whole, heading, called, lang).await? {
        take_back(db, &betting, &whole).await?;
        return Ok(Err(NoPredictions::PublishFailed));
    }
    Ok(Ok(whole.bet))
}
