//! Paying another member: who, then how much (`buildPayView` and what follows of
//! `rpgPanelService.ts`).
use super::typed_amount::{AMOUNT, TypedAmount};
use base_discord::{
    requests::messages::{
        Embed,
        components::Component,
        menus::{Asked, Menu},
    },
    server_content::server,
};
use discord_game_screens::{
    GameIcons, GameText, Panel, Route, Rpg, Screen, Seat, View, icons::colors,
};
use discord_shared::{
    checks::failures::Failed,
    screens::{
        embeds,
        forms::{Form, TextField},
    },
    sending::calls::{ComponentCall, FormCall, shown_name},
};
use guild_progression::{
    players::Playing,
    purses::Purse,
    refusals::{Refusal, Stopped},
};

/// What `rpg:nav:` calls the screen.
pub(super) const PAY: &str = "pay";
/// The button of the messages sent before the menu of the members.
pub(super) const OPEN: &str = "paymodal";
const PICK: &str = "payto";
/// The form, once sent.
pub(super) const PAID: &str = "paysubmit";
const LONGEST_TITLE: usize = 45;

struct PayScreen;

impl Screen for PayScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let balance = seat.player().await?.balance.to_string();
        let title = seat.said("rpg_hub_pay_modal_title");
        let purse = [
            ("balance", balance.as_str()),
            ("emoji", seat.settings().currency_emoji.as_str()),
        ];
        let embed = Embed {
            title: format!("{} {title}", seat.emojis.icon("rpgPay")),
            description: Some(seat.said_with("rpg_pay_pick_desc", &purse)),
            color: colors::TRADE,
            ..Embed::default()
        };
        let asked = Asked::one(
            Rpg::id(seat, PICK, &[]),
            seat.said("rpg_pay_select_placeholder"),
        );
        let members = Component::menu(Menu::of_members(asked));
        Ok(View::of_embeds(vec![embed]).with_rows([members, Rpg::home_row(seat)]))
    }
}

/// `false` for a button that isn't about paying.
pub(super) async fn pressed(
    seat: &Seat<'_>,
    pressed: &ComponentCall,
    route: &Route<'_>,
) -> Result<bool, Failed> {
    match (route.action, route.part(0)) {
        ("nav", Some(PAY)) | (OPEN, _) => PayScreen.show(seat).await?,
        (PICK, _) => ask_amount(seat, pressed).await?,
        _ => return Ok(false),
    }
    Ok(true)
}

/// Whom it is for travels in the name of the form. What is refused whatever the amount is
/// refused before one is typed.
async fn ask_amount(seat: &Seat<'_>, pressed: &ComponentCall) -> Result<(), Failed> {
    let chosen = pressed.resolved.as_ref();
    let Some(receiver) = chosen.and_then(|found| found.users.values().next()) else {
        return Ok(());
    };
    let receiver_id = receiver.id.to_string();
    if receiver_id == seat.user_id() {
        return seat.tell_error(seat.said("rpg_pay_no_self")).await;
    }
    if receiver.bot {
        return seat.tell_error(seat.said("rpg_pay_no_bot")).await;
    }
    let name = shown_name(None, receiver);
    let title = seat.said_with("rpg_pay_amount_title", &[("name", name)]);
    let id = Rpg::id(seat, PAID, &[&receiver_id]);
    let form = Form::new(id, title.shortened(LONGEST_TITLE)).with(
        seat.said("rpg_hub_pay_field_amount"),
        TextField::line(AMOUNT),
    );
    seat.call.open_form(&form).await
}

/// `false` for another form.
pub(super) async fn sent(
    seat: &Seat<'_>,
    form: &FormCall,
    route: &Route<'_>,
) -> Result<bool, Failed> {
    if route.action != PAID {
        return Ok(false);
    }
    match paid(seat, form, route.part(0).unwrap_or_default()).await {
        Ok(embed) => seat.show(Rpg::alone(seat, embed)).await?,
        Err(why) => seat.refuse(why).await?,
    }
    Ok(true)
}

async fn paid(seat: &Seat<'_>, form: &FormCall, receiver_id: &str) -> Result<Embed, Stopped> {
    if receiver_id.is_empty() {
        return Err(Refusal::of("rpg_hub_pay_invalid_recipient", &[]).into());
    }
    let amount = form.amount()?;
    if receiver_id == seat.user_id() {
        return Err(Refusal::of("rpg_pay_no_self", &[]).into());
    }
    let receiver = server::ask_user(receiver_id).await.ok().flatten();
    if receiver.is_none_or(|receiver| receiver.bot) {
        return Err(Refusal::of("rpg_pay_no_bot", &[]).into());
    }
    // More than a purse can hold is refused as any amount too big.
    let amount = i32::try_from(amount).unwrap_or(i32::MAX);
    let left = seat.transfer(receiver_id, amount).await?;

    let currency = seat.settings().currency_emoji.as_str();
    let amount = amount.to_string();
    let values = [
        ("amount", amount.as_str()),
        ("emoji", currency),
        ("id", receiver_id),
    ];
    let title = seat.said("rpg_pay_success_title");
    let told = seat.said_with("rpg_pay_success_desc", &values);
    let mut embed = embeds::success(seat.call.lang, &title, told).await;
    embed.fields.push((
        seat.said("rpg_pay_field_your_balance"),
        format!("**{}** {currency}", left.giver),
        false,
    ));
    Ok(embed)
}
