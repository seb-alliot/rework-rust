//! A prize dropped in the channel: the first who presses the button has it (`rpg_drop_claim:`
//! of `interactionHandler.ts`).
use runique::prelude::tracing;

use crate::hub::{AMOUNT, TypedAmount};
use base_discord::requests::messages::{
    self, Embed, Message,
    components::{Button, Component, Style},
};
use discord_game_screens::{Panel, Rpg, Seat, View};
use discord_shared::{
    checks::failures::Failed,
    screens::{
        forms::{Form, TextField},
        panels::{PRIMARY, SUCCESS},
    },
    sending::calls::{ComponentCall, FormCall},
};
use entities_games::rpg_drop::Model as DroppedPrize;
use guild_adventures::staff::{Prize, claim, forget, prepare};
use guild_progression::{players::Playing, refusals::Stopped};

/// What `rpg:` calls the form once sent.
pub(super) const SENT: &str = "admindropsubmit";
/// The button of the message, before the identifier of the drop.
pub const CLAIM: &str = "rpg_drop_claim:";
const KIND: &str = "type";

pub(super) fn form(seat: &Seat<'_>) -> Form {
    let kind = TextField::line(KIND).hint(seat.said("rpg_hub_admin_drop_type_hint"));
    let title = seat.said("rpg_hub_admin_drop_modal_title");
    Form::new(Rpg::id(seat, SENT, &[]), title)
        .with(seat.said("rpg_hub_admin_drop_field_type"), kind)
        .with(
            seat.said("rpg_hub_admin_drop_field_amount"),
            TextField::line(AMOUNT),
        )
}

/// Posts the drop in the channel the form was opened from.
pub(super) async fn post(seat: &Seat<'_>, form: &FormCall) -> Result<(), Failed> {
    let amount = form.amount().ok();
    let Some(amount) = amount.and_then(|amount| i32::try_from(amount).ok()) else {
        let why = seat.said("rpg_hub_invalid_amount");
        return seat.tell_failure("rpg_drop_error_title", why).await;
    };
    let prize = Prize::typed(form.text(KIND).unwrap_or_default());
    let drop = prepare(seat, prize, amount).await?;

    let message = Message::embed(Embed {
        title: seat.said("rpg_drop_title"),
        description: Some(described(seat, "rpg_drop_desc", &drop, &[])),
        color: PRIMARY,
        ..Embed::default()
    });
    let label = seat.said("rpg_drop_claim_button");
    let button = Button::new(Style::Success, format!("{CLAIM}{}", drop.id), label);
    let message = message.with_components(vec![Component::buttons(vec![button])]);
    let channel_id = seat.call.channel_ids.first().map_or("", String::as_str);
    if let Err(error) = messages::post(channel_id, &message).await {
        tracing::warn!(%error, guild_id = seat.guild_id(), "drop non posté");
        forget(seat.db(), &drop).await?;
        let why = seat.said("rpg_drop_error_desc");
        return seat.tell_failure("rpg_drop_error_title", why).await;
    }
    let posted = Message::text(seat.said("rpg_hub_admin_drop_posted"));
    seat.call.answer_privately(&posted).await
}

/// Somebody presses the button of a drop.
pub async fn claimed(call: &ComponentCall) -> Result<(), Failed> {
    call.update_later().await?;
    let Some(seat) = Seat::of(call).await? else {
        return Ok(());
    };
    let drop_id = call.custom_id.strip_prefix(CLAIM).unwrap_or_default();
    let drop = match claim(&seat, drop_id).await {
        Ok(drop) => drop,
        Err(why) => {
            let told = match why {
                Stopped::Refused(refusal) => seat.said_with(refusal.text, &refusal.values()),
                Stopped::Database(error) => {
                    tracing::error!(%error, guild_id = seat.guild_id(), "drop impossible à donner");
                    seat.said("x2_ih_drop_claim_failed")
                }
            };
            return call
                .answer_privately(&Message::text(format!("❌ {told}")))
                .await;
        }
    };
    let taken_by = [("userId", seat.user_id())];
    let embed = Embed {
        title: seat.said("x2_ih_drop_title"),
        description: Some(described(
            &seat,
            "x2_ih_drop_claimed_desc",
            &drop,
            &taken_by,
        )),
        color: SUCCESS,
        ..Embed::default()
    };
    let label = seat.said("x2_ih_drop_claimed_button");
    let button = Button::new(Style::Secondary, call.custom_id.as_str(), label).disabled(true);
    let view = View::of_embeds(vec![embed]).with_rows([Component::buttons(vec![button])]);
    seat.show(view).await
}

/// `text` with the amount and what it is of, and `more`.
fn described(seat: &Seat<'_>, text: &str, drop: &DroppedPrize, more: &[(&str, &str)]) -> String {
    let resource = seat.said(match Prize::of(drop) {
        Prize::Coins => "rpg_drop_resource_coins",
        Prize::Xp => "rpg_drop_resource_xp",
    });
    let amount = drop.amount.to_string();
    let mut values = vec![("amount", amount.as_str()), ("resource", resource.as_str())];
    values.extend_from_slice(more);
    seat.said_with(text, &values)
}
