//! The buttons and the menus of a family of screens. Each carries the family, what it
//! does, whose screen it is and what it needs: `rpg:shopbuy:<member>:<item>:…`.
use runique::prelude::*;

use crate::{icons::GameIcons, seat::Seat, view::View};
use base_discord::requests::messages::{
    Embed, Message,
    components::{Button, Component, Style},
};
use discord_shared::{checks::failures::Failed, language::said, sending::calls::Call};
use guild_progression::players::Playing;

/// What a button asks, and whose screen it is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route<'a> {
    pub action: &'a str,
    pub owner_id: &'a str,
    rest: Vec<&'a str>,
}

impl<'a> Route<'a> {
    /// What comes after the owner, from zero; `None` past the last.
    pub fn part(&self, at: usize) -> Option<&'a str> {
        self.rest.get(at).copied()
    }

    /// A number among them, zero when it isn't one.
    pub fn number(&self, at: usize) -> i32 {
        let part = self.part(at).and_then(|part| part.parse().ok());
        part.unwrap_or_default()
    }
}

pub trait Panel {
    /// Before the first `:`.
    const PREFIX: &'static str;
    /// What leads to the first screen, and what comes after the owner.
    const HOME: (&'static str, &'static [&'static str]);
    const HOME_LABEL: &'static str;

    /// The name of a button of the player.
    fn id(seat: &Seat<'_>, action: &str, rest: &[&str]) -> String {
        let mut id = format!("{}:{action}:{}", Self::PREFIX, seat.user_id());
        for part in rest {
            id.push(':');
            id.push_str(part);
        }
        id
    }

    /// `None` for a button of another family.
    fn route(custom_id: &str) -> Option<Route<'_>> {
        let mut parts = custom_id.split(':');
        if parts.next() != Some(Self::PREFIX) {
            return None;
        }
        let action = parts.next().filter(|action| !action.is_empty())?;
        let owner_id = parts.next().filter(|owner| !owner.is_empty())?;
        Some(Route {
            action,
            owner_id,
            rest: parts.collect(),
        })
    }

    /// The route, for the owner of the screen only: anybody else is told it isn't theirs.
    fn owned<'a>(
        call: &Call,
        custom_id: &'a str,
    ) -> impl Future<Output = Result<Option<Route<'a>>, Failed>> + Send {
        async move {
            let Some(route) = Self::route(custom_id) else {
                return Ok(None);
            };
            if route.owner_id == call.user_id {
                return Ok(Some(route));
            }
            let refusal = Message::text(said(call.lang, "rpg_hub_not_yours"));
            call.answer_privately(&refusal).await?;
            Ok(None)
        }
    }

    /// A button with an icon of the game; `label` is the key of its text.
    fn button(
        seat: &Seat<'_>,
        style: Style,
        (icon, label): (&str, &str),
        action: &str,
        rest: &[&str],
    ) -> Button {
        Button::new(style, Self::id(seat, action, rest), seat.said(label))
            .with_emoji(&seat.emojis.icon(icon))
    }

    /// Back to the first screen.
    fn home_button(seat: &Seat<'_>) -> Button {
        let (action, rest) = Self::HOME;
        let looks = ("rpgBack", Self::HOME_LABEL);
        Self::button(seat, Style::Secondary, looks, action, rest)
    }

    fn home_row(seat: &Seat<'_>) -> Component {
        Component::buttons(vec![Self::home_button(seat)])
    }

    /// An embed with nothing under it but the way back.
    fn alone(seat: &Seat<'_>, embed: Embed) -> View {
        View::of_embeds(vec![embed]).with_rows([Self::home_row(seat)])
    }

    /// The pages from one to the next, then the way back; the way back alone for a single
    /// page. `id_of` names the button of a page, the first being zero.
    fn pages_row(
        seat: &Seat<'_>,
        page: i32,
        page_count: i32,
        id_of: impl Fn(i32) -> String,
    ) -> Component {
        let mut buttons = Self::page_buttons(seat, page, page_count, id_of);
        buttons.push(Self::home_button(seat));
        Component::buttons(buttons)
    }

    /// The pages from one to the next, nothing for a single page.
    fn page_buttons(
        seat: &Seat<'_>,
        page: i32,
        page_count: i32,
        id_of: impl Fn(i32) -> String,
    ) -> Vec<Button> {
        let mut buttons = Vec::with_capacity(5);
        if page_count > 1 {
            let turning = |page: i32, label: &str| {
                Button::new(Style::Secondary, id_of(page), seat.said(label))
            };
            let place = format!("{} / {page_count}", page + 1);
            let here = Button::new(Style::Secondary, Self::id(seat, "noop", &[]), place);
            buttons.push(turning(page - 1, "rpg_shop_prev").disabled(page <= 0));
            buttons.push(here.disabled(true));
            buttons.push(turning(page + 1, "rpg_shop_next").disabled(page >= page_count - 1));
        }
        buttons
    }
}

/// The screens of `/rpg`.
pub struct Rpg;

impl Panel for Rpg {
    const PREFIX: &'static str = "rpg";
    const HOME: (&'static str, &'static [&'static str]) = ("nav", &["hub"]);
    const HOME_LABEL: &'static str = "rpg_hub_btn_back";
}

/// The screens of `/tower`.
pub struct Tower;

impl Panel for Tower {
    const PREFIX: &'static str = "twr";
    const HOME: (&'static str, &'static [&'static str]) = ("home", &[]);
    const HOME_LABEL: &'static str = "tower_btn_home";
}
