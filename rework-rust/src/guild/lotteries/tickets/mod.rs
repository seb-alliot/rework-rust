//! What a member does with the buttons of a lottery: taking tickets, asking the staff for
//! them, seeing their own.
// Bot: lotteryService.ts, `handleLotteryInteraction`.
mod asking;
mod buying;
pub(crate) mod counting;
mod payment;
mod showing;

pub use buying::buy;
pub use showing::{held_by, offers_to_pick};

use runique::{prelude::*, translation::Lang};

use super::{announcement::say, stored::Offer};
use base_database::db::now;
use entities_games::{
    lottery::{Entity, Model},
    lottery_purchase as purchase,
};

/// Who clicks, and where.
pub struct Clicker<'a> {
    pub guild_id: &'a str,
    pub user_id: &'a str,
    pub role_ids: &'a [String],
    /// The language of the server.
    pub lang: Lang,
}

impl Clicker<'_> {
    /// The lottery the button is of; `None` once it is gone, or for one of another server.
    pub(crate) async fn lottery(&self, db: &ADb, id: &str) -> Result<Option<Model>, DbErr> {
        let lottery = Entity::find_by_id(id).one(db).await?;
        Ok(lottery.filter(|lottery| lottery.guild_id == self.guild_id))
    }

    /// What to tell a member who has none of the roles the lottery is kept for.
    fn lacks_role(&self, lottery: &Model) -> Option<String> {
        let wanted = lottery.required_role_ids.as_deref().unwrap_or_default();
        if wanted.is_empty() || wanted.iter().any(|id| self.role_ids.contains(id)) {
            return None;
        }
        let wanted: Vec<String> = wanted.iter().map(|id| format!("<@&{id}>")).collect();
        let roles = wanted.join(", ");
        let told = say(self.lang, "lottery_buy_role_missing", &[("roles", &roles)]);
        Some(told)
    }
}

/// Why tickets aren't counted.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Refusal {
    /// Drawn, called off, or past its end.
    Closed,
    SoldOut,
    /// Past what a member may hold.
    Limit,
    NoCoins,
    NoItems,
    ItemGone,
    GameOff,
    EconomyOff,
    FreeTaken,
    /// The member already waits for an answer of the staff.
    AlreadyAsked,
    /// The staff already answered this request.
    AlreadyDecided,
}

/// What cuts a purchase short: its transaction is then undone.
#[derive(Debug)]
pub(crate) enum Stopped {
    Refused(Refusal),
    Failed(DbErr),
}

impl From<Refusal> for Stopped {
    fn from(refusal: Refusal) -> Self {
        Self::Refused(refusal)
    }
}

impl From<DbErr> for Stopped {
    fn from(error: DbErr) -> Self {
        Self::Failed(error)
    }
}

/// The line kept of what a member took: the offer is copied, for its price to be given
/// back as it was paid.
fn kept(lottery: &Model, offer: &Offer<'_>, user_id: &str, status: &str) -> purchase::ActiveModel {
    purchase::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        lottery_id: Set(lottery.id.clone()),
        guild_id: Set(lottery.guild_id.clone()),
        user_id: Set(user_id.to_string()),
        tickets: Set(offer.terms.tickets()),
        offer: Set(serde_json::json!(offer)),
        offer_kind: Set(offer.terms.kind().to_string()),
        status: Set(status.to_string()),
        created_at: Set(now()),
        ..Default::default()
    }
}
