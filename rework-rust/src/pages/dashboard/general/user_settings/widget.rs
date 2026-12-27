//! The widget tab: the member's card on their Discord profile, and the staff
//! who have one. Pushing a card to Discord stays with the bot.
use runique::prelude::{serde_json::Value, *};

use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use entities_settings::widget_subscription::{Column, Entity};
use guild_preferences as preferences;
use tools::{
    answers::route_answers::read_answer,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, day, number, text},
    },
};

/// What the script says.
const SAID: &[&str] = &[
    "pwp_copied",
    "pwp_copy_failed",
    "pwp_copying",
    "pwp_hide",
    "pwp_script_copied",
    "pwp_script_copy_failed",
    "pwp_show",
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
    said: &'static Texts,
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
        let token = match mine.and_then(|card| card.token.clone()) {
            Some(token) => token,
            // A card made before the tokens existed gets its own when it is read.
            None if is_active => {
                let read = preferences::widget::read(visit.engine(), visit.member.clone());
                let answer = read_answer::<Value>(read).await.unwrap_or_default();
                let token = answer["mySubscription"]["token"].as_str();
                token.unwrap_or_default().to_string()
            }
            None => String::new(),
        };
        Ok(Self {
            is_active,
            state: text(if is_active {
                "pwp_active"
            } else {
                "pwp_inactive"
            }),
            count: number(cards.len() as i64),
            token,
            has_cards: !cards.is_empty(),
            subscribers: cards
                .iter()
                .filter(|card| card.enabled)
                .map(|card| Subscriber {
                    user_id: card.user_id.clone(),
                    since: day(&card.created_at.and_utc(), &zone),
                })
                .collect(),
            said: kept_texts(SAID),
        })
    }
}
