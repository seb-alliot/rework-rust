//! The widget tab: the member's card on their Discord profile, and the staff
//! who have one. Pushing a card to Discord stays with the bot.
use runique::prelude::*;

use crate::{
    common::response::Failure,
    entities::widget_subscription::{Column, Entity},
    pages::dashboard::shared::{
        member_visit::Visit,
        translated_texts::{Texts, day, number, text, texts},
    },
};

/// What the script says.
const SAID: &[&str] = &[
    "pwp_activate_failed",
    "pwp_copied",
    "pwp_copy_failed",
    "pwp_copying",
    "pwp_disable_failed",
    "pwp_disabled",
    "pwp_hide",
    "pwp_refresh_all_done",
    "pwp_refresh_all_failed",
    "pwp_refresh_all_partial",
    "pwp_refreshed",
    "pwp_script_copied",
    "pwp_script_copy_failed",
    "pwp_show",
    "pwp_sync_failed",
    "pwp_synced",
    "pwp_token_rotate_failed",
    "pwp_token_rotated",
    "pulse_refresh_error",
];

/// A member of the staff whose card is on.
#[derive(Serialize)]
struct Subscriber {
    user_id: String,
    since: String,
}

/// What `components/user_settings/widget.html` shows.
#[derive(Serialize)]
pub struct Widget {
    is_active: bool,
    state: String,
    /// How many cards the server has, on or off.
    count: String,
    /// The member's own, a secret of theirs; empty when it has none yet.
    token: String,
    subscribers: Vec<Subscriber>,
    /// Whether the server has any card, on or off.
    has_cards: bool,
    said: Texts,
}

impl Widget {
    pub async fn read(engine: &AEngine, visit: &Visit) -> Result<Self, Failure> {
        let cards = Entity::find()
            .filter(Column::GuildId.eq(visit.guild_id()))
            .order_by_desc(Column::CreatedAt)
            .all(&engine.db);
        let (cards, zone) = tokio::try_join!(cards, visit.timezone(engine))?;
        let mine = cards
            .iter()
            .find(|card| card.user_id == visit.member.session.user_id);
        let is_active = mine.is_some_and(|card| card.enabled);
        Ok(Self {
            is_active,
            state: text(if is_active {
                "pwp_active"
            } else {
                "pwp_inactive"
            }),
            count: number(cards.len() as i64),
            token: mine.and_then(|card| card.token.clone()).unwrap_or_default(),
            has_cards: !cards.is_empty(),
            subscribers: cards
                .iter()
                .filter(|card| card.enabled)
                .map(|card| Subscriber {
                    user_id: card.user_id.clone(),
                    since: day(&card.created_at.and_utc(), &zone),
                })
                .collect(),
            said: texts(SAID),
        })
    }
}
