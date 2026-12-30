//! The cards the staff gets for a detection: what was found, what was done, and the buttons
//! that decide. What only links somewhere is in the menu.
// Bot: aegisAlerts.ts, `alertRows`, `postAlert`.
mod bodies;

pub use bodies::{LongHarassment, conflict, distress, harassment, long_harassment, toxic};

use runique::{prelude::*, translation::Lang};

use super::buttons::PREFIX;
use base_discord::requests::messages::{
    Message,
    action_card::{ActionCard, MenuAction, MenuGroup},
    components::{Button, Style},
    post as post_message,
};
use base_web::response::Failure;
use entities_protection::aegis_detection::{Column, Entity, Model};
use guild_discord_logs::event_channel::channel_for;
use guild_moderation::bot_texts::said;

/// The event of the journals: the server may have turned it off.
const EVENT: &str = "aegis_alert";
const SIGNED: &str = "Kotbo × AegisAI";

/// What a card says, whatever its buttons.
pub struct Body {
    color: u32,
    title: String,
    texts: Vec<String>,
}

/// Posts the card where the server wants it, and keeps where it is, for the decision to be
/// added there. One that can't be posted is only logged: the detection stays on its page.
pub async fn post(
    db: &ADb,
    chosen_channel: Option<&str>,
    detection: &Model,
    body: Body,
    may_unslow: bool,
    lang: Lang,
) {
    let guild_id = detection.guild_id.as_str();
    let posted = async {
        let Some(channel_id) = channel_for(db, guild_id, EVENT, chosen_channel).await? else {
            tracing::debug!(guild_id, "aucun salon pour la carte AegisAI");
            return Ok(());
        };
        let card = card_of(detection, body, may_unslow, lang);
        let message_id = post_message(&channel_id, &Message::from(card)).await?;
        Entity::update_many()
            .col_expr(Column::AlertChannelId, Expr::value(channel_id))
            .col_expr(Column::AlertMessageId, Expr::value(message_id))
            .filter(Column::Id.eq(detection.id.as_str()))
            .exec(db)
            .await?;
        Ok::<_, Failure>(())
    };
    if let Err(error) = posted.await {
        let detection_id = detection.id.as_str();
        tracing::warn!(?error, guild_id, detection_id, "carte AegisAI non postée");
    }
}

fn card_of(detection: &Model, body: Body, may_unslow: bool, lang: Lang) -> ActionCard {
    let links = links(detection, lang);
    ActionCard {
        color: body.color,
        title: body.title,
        body: body.texts,
        image: None,
        facts: vec![
            SIGNED.to_string(),
            format!("<t:{}:R>", Utc::now().timestamp()),
        ],
        buttons: buttons(detection, may_unslow, lang),
        menu: vec![MenuGroup::new(said(lang, "action_menu_staff", &[]), links)],
    }
}

/// What is left to decide.
fn buttons(detection: &Model, may_unslow: bool, lang: Lang) -> Vec<Button> {
    let button = |style, verdict: &str, key: &str| {
        let id = format!("{PREFIX}{verdict}:{}", detection.id);
        Button::new(style, id, said(lang, key, &[]))
    };
    let is_pending = detection.status == "PENDING";
    let mut buttons = Vec::new();
    if is_pending && detection.kind == "TOXIC" {
        buttons.push(button(Style::Danger, "confirm", "y3_aegis_btn_confirm"));
    } else if is_pending {
        buttons.push(button(Style::Primary, "confirm", "y3_aegis_btn_handled"));
    } else if may_unslow {
        buttons.push(button(Style::Secondary, "unslow", "y3_aegis_btn_unslow"));
    }
    if is_pending || detection.status == "AUTO" {
        let key = if detection.kind == "DISTRESS" {
            "y3_aegis_btn_false_alarm"
        } else {
            "y3_aegis_btn_false_positive"
        };
        buttons.push(button(Style::Secondary, "dismiss", key));
    }
    buttons
}

/// The message, unless the bot removed it, and the proof, which outlives it.
fn links(detection: &Model, lang: Lang) -> Vec<MenuAction> {
    let who_may = said(lang, "action_access_moderator", &[]);
    let link = |url: &str, key: &str| {
        MenuAction::link(url, said(lang, key, &[])).described(who_may.as_str())
    };
    let mut links = Vec::new();
    if let Some(message_id) = detection.message_id.as_deref()
        && detection.status != "AUTO"
        && detection.source != "NICKNAME"
    {
        let (guild_id, channel_id) = (&detection.guild_id, &detection.channel_id);
        let url = format!("https://discord.com/channels/{guild_id}/{channel_id}/{message_id}");
        links.push(link(&url, "y3_aegis_btn_view"));
    }
    let is_address = |url: &&str| url.starts_with("https://") || url.starts_with("http://");
    if let Some(url) = detection.evidence_url.as_deref().filter(is_address) {
        links.push(link(url, "y3_aegis_btn_proof"));
    }
    links
}
