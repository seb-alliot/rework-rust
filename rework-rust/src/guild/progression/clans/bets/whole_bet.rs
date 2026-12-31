//! A bet with its sides and everyone on them: its money is theirs.
use runique::{prelude::*, sea_orm::DatabaseTransaction};

use super::{INVITED, JOINED, OPEN_TO_ALL};
use entities_games::{clan_bet as bet, clan_bet_participant as participant, clan_bet_side as side};

pub struct WholeBet {
    /// The server on Discord: in a network, the row is kept under another one.
    pub guild_id: String,
    pub bet: bet::Model,
    pub sides: Vec<side::Model>,
    pub participants: Vec<participant::Model>,
}

/// What someone put in, credit included: what was written, and not the stake announced,
/// or a verdict would make points out of nothing.
pub fn engaged(one: &participant::Model) -> i64 {
    i64::from(Ord::max(0, one.escrow)) + i64::from(Ord::max(0, one.debt))
}

pub(super) fn engaged_by(members: &[&participant::Model]) -> i64 {
    Iterator::sum(members.iter().map(|one| engaged(one)))
}

impl WholeBet {
    /// The bet `bet_id` of the server; `None` when it isn't there.
    pub async fn read(
        db: &ADb,
        guild_id: &str,
        data_id: &str,
        bet_id: &str,
    ) -> Result<Option<Self>, DbErr> {
        let bet = search!(bet::Entity => Id eq bet_id, GuildId eq data_id)
            .first(db)
            .await?;
        match bet {
            Some(bet) => Ok(Some(Self::around(db, guild_id, bet).await?)),
            None => Ok(None),
        }
    }

    /// The same, which nobody else changes until the end of `transaction`.
    pub(super) async fn held(
        transaction: &DatabaseTransaction,
        guild_id: &str,
        data_id: &str,
        bet_id: &str,
    ) -> Result<Option<Self>, DbErr> {
        let bet = search!(bet::Entity => Id eq bet_id, GuildId eq data_id)
            .into_select()
            .lock_exclusive()
            .one(transaction)
            .await?;
        match bet {
            Some(bet) => Ok(Some(Self::around(transaction, guild_id, bet).await?)),
            None => Ok(None),
        }
    }

    /// `bet`, with its sides and who is on them.
    pub(super) async fn around<C: ConnectionTrait>(
        db: &C,
        guild_id: &str,
        bet: bet::Model,
    ) -> Result<Self, DbErr> {
        let bet_id = bet.id.as_str();
        let sides = search!(side::Entity => BetId eq bet_id, asc Position)
            .into_select()
            .all(db)
            .await?;
        let participants = search!(participant::Entity => BetId eq bet_id, asc JoinedAt)
            .into_select()
            .all(db)
            .await?;
        Ok(Self {
            guild_id: guild_id.to_string(),
            bet,
            sides,
            participants,
        })
    }

    /// Those with a stake. Who is only invited paid nothing.
    pub fn joined(&self) -> Vec<&participant::Model> {
        let everyone = self.participants.iter();
        everyone.filter(|one| one.status == JOINED).collect()
    }

    /// The same, on one side.
    pub fn joined_on(&self, side: &side::Model) -> Vec<&participant::Model> {
        let mut joined = self.joined();
        joined.retain(|one| one.side_id == side.id);
        joined
    }

    pub(super) fn invited(&self) -> impl Iterator<Item = &participant::Model> {
        self.participants.iter().filter(|one| one.status == INVITED)
    }

    /// Everything at stake.
    pub fn pot(&self) -> i64 {
        engaged_by(&self.joined())
    }

    /// Whether someone may still take a place there; a seat kept for a guest is taken.
    pub fn has_room(&self, side: &side::Model) -> bool {
        let Some(capacity) = side.capacity else {
            return true;
        };
        let taken = self.participants.iter().filter(|one| {
            one.side_id == side.id && (one.status == JOINED || one.status == INVITED)
        });
        i64::try_from(taken.count()).is_ok_and(|taken| taken < i64::from(capacity))
    }

    /// Whether at least two sides have someone.
    pub fn has_opposition(&self) -> bool {
        let taken = self.sides.iter();
        taken
            .filter(|side| !self.joined_on(side).is_empty())
            .count()
            >= 2
    }

    /// Whether nobody is awaited any more. Without a number of places, nothing says so:
    /// the bet waits for its date, or for its author.
    pub(super) fn is_complete(&self) -> bool {
        self.has_opposition()
            && self
                .sides
                .iter()
                .all(|side| side.capacity.is_some() && !self.has_room(side))
    }

    /// Whether someone may still come: only the guests, unless it is open to all.
    pub(super) fn may_fill(&self) -> bool {
        if self.bet.access == OPEN_TO_ALL {
            return self.sides.iter().any(|side| self.has_room(side));
        }
        self.invited().next().is_some()
    }

    /// The place of a member, under any of their accounts.
    pub fn of_member(&self, accounts: &[String]) -> Option<&participant::Model> {
        let mut everyone = self.participants.iter();
        everyone.find(|one| accounts.contains(&one.user_key))
    }

    pub fn winning_side(&self) -> Option<&side::Model> {
        let winning = self.bet.winning_side_id.as_ref()?;
        self.sides.iter().find(|side| side.id == *winning)
    }

    /// The address of its message.
    pub(super) fn link(&self) -> Option<String> {
        let message_id = self.bet.message_id.as_ref()?;
        let (guild_id, channel_id) = (&self.guild_id, &self.bet.channel_id);
        Some(format!(
            "https://discord.com/channels/{guild_id}/{channel_id}/{message_id}"
        ))
    }
}
