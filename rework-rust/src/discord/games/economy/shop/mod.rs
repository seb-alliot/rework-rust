//! `/shop`: the offers of the server, paid in its coins, and the subscriptions of the
//! member (`shopPanel.ts`).
//!
//! A panel only its member sees. Its buttons are named `shop:<action>`, with the offer or
//! the subscription after it.
mod offers;
mod subscriptions;

use runique::prelude::*;

use base_discord::requests::messages::{
    Embed, Message,
    components::{Button, Component, Style},
    menus::{Asked as Question, Menu},
};
use base_writing::{format::is_row_id, sent_values::cut_text};
use discord_game_screens::Seat;
use discord_shared::{
    checks::failures::Failed,
    screens::{
        forms::{Form, TextField},
        panels::PRIMARY,
    },
    sending::calls::{Call, CommandCall, ComponentCall, FormCall},
};
use entities_games::shop_offer::{self as offer, ShopOfferKind};
use guild_core::network::data_server_of;
use guild_economy::shop::purchase::{self, Asked};
use guild_progression::{players::Playing, refusals::Stopped};

const GOOD: u32 = 0x16_a3_4a;
const BAD: u32 = 0xef_44_44;
/// The longest description of an embed the panel writes.
const LONGEST: usize = 4_000;
const LONGEST_BUTTON: usize = 80;
/// Of the title of a form, and of its labels.
const LONGEST_LABEL: usize = 45;
const LONGEST_CODE: u16 = 32;
const LONGEST_NOTE: u16 = 500;

/// What an action did, shown above the rest.
struct Outcome {
    told: String,
    is_good: bool,
}

/// The color of the panel, and its first line.
fn heading(outcome: Option<&Outcome>) -> (u32, String) {
    outcome.map_or((PRIMARY, String::new()), |outcome| {
        let color = if outcome.is_good { GOOD } else { BAD };
        (color, format!("**{}**", outcome.told))
    })
}

/// The parts that say something, an empty line between them.
fn paragraphs(parts: &[&str]) -> Option<String> {
    let parts: Vec<&str> = parts
        .iter()
        .copied()
        .filter(|part| !part.is_empty())
        .collect();
    Some(cut_text(&parts.join("\n\n"), LONGEST).to_string())
}

fn back_button(seat: &Seat<'_>) -> Button {
    Button::new(Style::Secondary, "shop:back", seat.said("shop_cmd_back"))
}

async fn data_id(seat: &Seat<'_>) -> String {
    data_server_of(seat.db(), seat.guild_id(), offer::Entity).await
}

/// The action of a button or a menu, and what it is about when it is one of our rows.
fn read_id(custom_id: &str) -> (&str, Option<&str>) {
    let mut parts = custom_id.split(':').skip(1);
    let action = parts.next().unwrap_or_default();
    (action, parts.next().filter(|id| is_row_id(id)))
}

/// `/shop`.
pub async fn open(call: &CommandCall) -> Result<(), Failed> {
    if call.guild_id.is_none() {
        return Ok(());
    }
    call.answer_later_privately().await?;
    let Some(seat) = Seat::of(call).await? else {
        return Ok(());
    };
    call.edit_answer(&offers::home(&seat, "").await?).await
}

pub async fn pressed(call: &ComponentCall) -> Result<(), Failed> {
    match read_id(&call.custom_id) {
        ("back", _) => {
            let Some(seat) = begun(call).await? else {
                return Ok(());
            };
            call.update(offers::home(&seat, "").await?).await
        }
        ("mine", _) => {
            let Some(seat) = begun(call).await? else {
                return Ok(());
            };
            call.update(subscriptions::list(&seat, None).await?).await
        }
        (action @ ("subcancel" | "subresume"), Some(subscription_id)) => {
            let Some(seat) = begun(call).await? else {
                return Ok(());
            };
            let is_ending = action == "subcancel";
            let done = subscriptions::set_ending(&seat, subscription_id, is_ending).await;
            call.update(subscriptions::list(&seat, Some(&done)).await?)
                .await
        }
        ("buy", Some(offer_id)) => {
            let asked = Asked {
                offer_id,
                ..Asked::default()
            };
            buy(call, &asked).await
        }
        ("gift", Some(offer_id)) => ask_recipient(call, offer_id).await,
        ("order", Some(offer_id)) => ask_details(call, offer_id).await,
        _ => Ok(()),
    }
}

/// An offer picked in the list, or the member a present is for.
pub async fn chosen(call: &ComponentCall) -> Result<(), Failed> {
    let first = call.values.first().map(String::as_str);
    match read_id(&call.custom_id) {
        ("pick", _) => {
            let Some(seat) = begun(call).await? else {
                return Ok(());
            };
            match first.filter(|id| is_row_id(id)) {
                Some(offer_id) => {
                    call.update(offers::card(&seat, offer_id, None).await?)
                        .await
                }
                None => Ok(()),
            }
        }
        ("giftto", Some(offer_id)) => {
            let asked = Asked {
                offer_id,
                recipient_id: first,
                ..Asked::default()
            };
            buy(call, &asked).await
        }
        _ => Ok(()),
    }
}

/// An offer ordered with a code, or with a message to the staff.
pub async fn sent(call: &FormCall) -> Result<(), Failed> {
    let ("order", Some(offer_id)) = read_id(&call.custom_id) else {
        return Ok(());
    };
    let field = |name: &str| call.text(name).unwrap_or_default().trim();
    let asked = Asked {
        offer_id,
        recipient_id: None,
        code: field("code"),
        note: field("note"),
    };
    // Every button of the panel is on a message; a form opened by a command has none.
    if call.message.is_none() {
        call.answer_later_privately().await?;
    }
    buy(call, &asked).await
}

/// Discord waits three seconds, and a purchase may take more: it is told first.
async fn begun(call: &Call) -> Result<Option<Seat<'_>>, Failed> {
    if !call.has_begun() {
        call.update_later().await?;
    }
    Ok(Seat::of(call).await?)
}

async fn buy(call: &Call, asked: &Asked<'_>) -> Result<(), Failed> {
    let Some(seat) = begun(call).await? else {
        return Ok(());
    };
    let outcome = match purchase::buy(&seat, asked).await {
        Ok(order) => {
            let text = if offers::is_waiting(&order) {
                "site_shop_pending"
            } else if order.recipient_id == order.buyer_id {
                "site_shop_bought"
            } else {
                "site_shop_gifted"
            };
            Outcome {
                told: seat.said_with(text, &[("name", &order.offer_name)]),
                is_good: true,
            }
        }
        Err(why) => refusal(&seat, why),
    };
    call.update(offers::card(&seat, asked.offer_id, Some(&outcome)).await?)
        .await
}

fn refusal(seat: &Seat<'_>, why: Stopped) -> Outcome {
    let told = match why {
        Stopped::Refused(refusal) => seat.said_with(refusal.text, &refusal.values()),
        Stopped::Database(error) => {
            let guild_id = seat.guild_id();
            tracing::error!(%error, guild_id, "action de la boutique impossible");
            seat.said("site_error_generic")
        }
    };
    Outcome {
        told,
        is_good: false,
    }
}

async fn ask_recipient(call: &Call, offer_id: &str) -> Result<(), Failed> {
    let Some(seat) = Seat::of(call).await? else {
        return Ok(());
    };
    let offer = offers::named(&seat, offer_id).await?;
    let name = offer.as_ref().map_or("", |offer| offer.name.as_str());
    let embed = Embed {
        description: Some(seat.said_with("shop_cmd_gift_pick", &[("name", name)])),
        color: PRIMARY,
        ..Embed::default()
    };
    let question = Question::one(
        format!("shop:giftto:{offer_id}"),
        seat.said("shop_cmd_gift_placeholder"),
    );
    let rows = vec![
        Component::menu(Menu::of_members(question)),
        Component::buttons(vec![back_button(&seat)]),
    ];
    call.update(Message::embed(embed).with_components(rows))
        .await
}

async fn ask_details(call: &Call, offer_id: &str) -> Result<(), Failed> {
    let Some(seat) = Seat::of(call).await? else {
        return Ok(());
    };
    let Some(offer) = offers::named(&seat, offer_id).await? else {
        return Ok(());
    };
    let title = seat.said_with("shop_cmd_modal_title", &[("name", &offer.name)]);
    let code = TextField::line("code").optional().at_most(LONGEST_CODE);
    let mut form = Form::new(
        format!("shop:order:{offer_id}"),
        cut_text(&title, LONGEST_LABEL),
    )
    .with(seat.said("shop_cmd_modal_code"), code);
    if offer.kind == ShopOfferKind::Custom {
        let label = seat.said("site_shop_note_label");
        let note = TextField::paragraph("note").at_most(LONGEST_NOTE);
        form = form.with(cut_text(&label, LONGEST_LABEL), note);
    }
    call.open_form(&form).await
}
