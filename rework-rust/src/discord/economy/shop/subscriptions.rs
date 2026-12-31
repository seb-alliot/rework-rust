//! The subscriptions of a member: when the next charge is, and how to end them.
use runique::prelude::*;
use runique::sea_orm::Select;

use super::{LONGEST_BUTTON, Outcome, back_button, data_id, heading, paragraphs, refusal};
use base_bot::told::after_write::tell_site;
use base_discord::requests::messages::{
    Embed, Message,
    components::{Button, Component, Style},
};
use base_writing::sent_values::cut_text;
use discord_game_screens::Seat;
use entities_games::{
    shop_offer as offer,
    shop_subscription::{Column, Entity, Model, ShopSubscriptionStatus},
};
use guild_economy::shop::{orders::told::Currency, renewals};
use guild_progression::{players::Playing, refusals::Refusal};

/// Four rows of five buttons, and one for the way back.
const MOST: u64 = 20;
const A_ROW: usize = 5;

pub fn running(data_id: &str, user_id: &str) -> Select<Entity> {
    search!(Entity =>
        GuildId eq data_id, UserId eq user_id, Status ne ShopSubscriptionStatus::Ended)
    .into_select()
}

pub async fn list(seat: &Seat<'_>, outcome: Option<&Outcome>) -> Result<Message, DbErr> {
    let data_id = data_id(seat).await;
    let running = running(&data_id, seat.user_id())
        .find_also_related(offer::Entity)
        .order_by_asc(Column::CreatedAt)
        .limit(MOST)
        .all(seat.db())
        .await?;
    // An offer takes its subscriptions with it when it is erased: each has its own.
    let shown: Vec<(&Model, &str)> = running
        .iter()
        .filter_map(|(subscription, offer)| Some((subscription, offer.as_ref()?.name.as_str())))
        .collect();
    let lines = shown.iter().map(|(subscription, name)| {
        let price = seat.settings().amount(subscription.price);
        let next = Some(subscription.next_charge_at);
        let (text, date) = if subscription.status == ShopSubscriptionStatus::Grace {
            ("site_shop_sub_grace", subscription.grace_until)
        } else if subscription.cancel_at_period_end {
            ("site_shop_sub_ends", next)
        } else {
            ("site_shop_sub_next", next)
        };
        let date = date.map_or_else(
            || "?".to_string(),
            |date| format!("<t:{}:D>", date.and_utc().timestamp()),
        );
        let state = seat.said_with(text, &[("date", &date)]);
        format!("**{name}** · {price}\n{state}")
    });
    let mut lines = lines.collect::<Vec<_>>().join("\n\n");
    if lines.is_empty() {
        lines = seat.said("shop_cmd_mine_empty");
    }
    let (color, told) = heading(outcome);
    let embed = Embed {
        title: seat.said("shop_cmd_mine_title"),
        description: paragraphs(&[&told, &lines]),
        color,
        ..Embed::default()
    };
    let rows = shown.chunks(A_ROW).map(|row| {
        let buttons = row.iter().map(|&(subscription, name)| {
            let (action, style, text) = if subscription.cancel_at_period_end {
                ("subresume", Style::Success, "shop_cmd_sub_resume")
            } else {
                ("subcancel", Style::Danger, "shop_cmd_sub_cancel")
            };
            let label = seat.said_with(text, &[("name", name)]);
            let id = format!("shop:{action}:{}", subscription.id);
            Button::new(style, id, cut_text(&label, LONGEST_BUTTON))
        });
        Component::buttons(buttons.collect())
    });
    let mut rows: Vec<Component> = rows.collect();
    rows.push(Component::buttons(vec![back_button(seat)]));
    Ok(Message::embed(embed).with_components(rows))
}

/// Ends the subscription with the period already paid, or has it go on after all.
pub async fn set_ending(seat: &Seat<'_>, subscription_id: &str, is_ending: bool) -> Outcome {
    let (db, user_id) = (seat.db(), seat.user_id());
    let data_id = data_id(seat).await;
    match renewals::set_ending(db, &data_id, user_id, subscription_id, is_ending).await {
        Ok(true) => {
            let guild_id = seat.guild_id();
            tell_site(guild_id, "module:shop");
            tell_site(guild_id, format!("user:{user_id}"));
            let text = if is_ending {
                "site_shop_sub_cancelled"
            } else {
                "site_shop_sub_resumed"
            };
            Outcome {
                told: seat.said(text),
                is_good: true,
            }
        }
        Ok(false) => refusal(seat, Refusal::of("site_shop_err_unavailable", &[]).into()),
        Err(error) => refusal(seat, error.into()),
    }
}
