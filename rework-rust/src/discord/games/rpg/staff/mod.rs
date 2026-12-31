//! What the administrators do from `/rpg`: set a number of a player, drop a prize in the
//! channel, start a part of the game over (`buildAdminView` of `rpgPanelService.ts`).
pub mod drops;
mod figures;
pub mod resets;

use base_discord::requests::messages::{
    Embed, Message,
    components::{Button, Component, Style},
    menus::{Asked, Choice, Menu},
};
use discord_game_screens::{Panel, Route, Rpg, Screen, Seat, View};
use discord_shared::{
    checks::failures::Failed,
    sending::calls::{Call, ComponentCall, FormCall},
};
use guild_adventures::staff::Figure;
use guild_progression::refusals::Stopped;
use twilight_model::guild::Permissions;

/// What `rpg:nav:` calls the screen.
pub const ADMIN: &str = "admin";
const RESET: &str = "adminresetselect";
const SET: &str = "adminsetopen";
const DROP: &str = "admindropopen";
/// `COLORS.warning` of `apps/bot/src/utils/embeds.ts`.
const WARNING: u32 = 0xfee75c;

pub trait Administers {
    /// Administers the server: managing it isn't enough here.
    fn is_admin(&self) -> bool;
}

impl Administers for Call {
    fn is_admin(&self) -> bool {
        let member = self.member.as_ref();
        let permissions = member.and_then(|member| member.permissions);
        permissions.is_some_and(|own| own.contains(Permissions::ADMINISTRATOR))
    }
}

struct StaffScreen;

impl Screen for StaffScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let embed = Embed {
            title: seat.said("rpg_hub_admin_title"),
            description: Some(seat.said("rpg_hub_admin_desc")),
            color: WARNING,
            ..Embed::default()
        };
        let parts = resets::PARTS.iter().map(|part| Choice {
            label: seat.said(part.label),
            value: part.key.to_string(),
            ..Choice::default()
        });
        let asked = Asked::one(
            Rpg::id(seat, RESET, &[]),
            seat.said("rpg_hub_admin_reset_placeholder"),
        );
        let mut buttons: Vec<Button> = Figure::EACH
            .into_iter()
            .map(|figure| {
                let id = Rpg::id(seat, SET, &[figure.key()]);
                Button::new(Style::Secondary, id, seat.said(figures::label_of(figure)))
            })
            .collect();
        buttons.push(Button::new(
            Style::Primary,
            Rpg::id(seat, DROP, &[]),
            seat.said("rpg_hub_admin_btn_drop"),
        ));
        buttons.push(Rpg::home_button(seat));
        Ok(View::of_embeds(vec![embed]).with_rows([
            Component::menu(Menu::of_choices(asked, parts.collect())),
            Component::buttons(buttons),
        ]))
    }
}

/// `false` for a button that isn't for the staff.
pub async fn pressed(
    seat: &Seat<'_>,
    pressed: &ComponentCall,
    route: &Route<'_>,
) -> Result<bool, Failed> {
    let first = route.part(0);
    if !matches!(
        (route.action, first),
        ("nav", Some(ADMIN)) | (RESET | SET | DROP, _)
    ) {
        return Ok(false);
    }
    if !seat.call.is_admin() {
        refuse_others(seat).await?;
        return Ok(true);
    }
    match route.action {
        RESET => {
            let part = pressed.values.first().and_then(|key| resets::named(key));
            if let Some(part) = part {
                resets::ask(seat, part).await?;
            }
        }
        SET => {
            if let Some(figure) = first.and_then(Figure::named) {
                let form = figures::form(seat, figure);
                seat.call.open_form(&form).await?;
            }
        }
        DROP => seat.call.open_form(&drops::form(seat)).await?,
        _ => StaffScreen.show(seat).await?,
    }
    Ok(true)
}

/// `false` for a form that isn't for the staff.
pub async fn sent(seat: &Seat<'_>, form: &FormCall, route: &Route<'_>) -> Result<bool, Failed> {
    if !matches!(route.action, figures::SENT | drops::SENT) {
        return Ok(false);
    }
    if !seat.call.is_admin() {
        refuse_others(seat).await?;
    } else if route.action == drops::SENT {
        drops::post(seat, form).await?;
    } else if let Some(figure) = route.part(0).and_then(Figure::named) {
        figures::set(seat, form, figure).await?;
    }
    Ok(true)
}

/// They lost the right since, or the screen was drawn before.
async fn refuse_others(seat: &Seat<'_>) -> Result<(), Failed> {
    let refusal = Message::text(seat.said("rpg_hub_admin_only"));
    seat.call.answer_privately(&refusal).await
}
