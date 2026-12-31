//! The journeys and their events (`buildTravelView` and what follows of `rpgPanelService.ts`).
use runique::prelude::*;

use base_discord::requests::messages::{
    Embed,
    components::{Button, Component, Style},
};
use base_writing::sent_values::cut_text;
use discord_game_screens::{
    Panel, QuickDrinks, Route, Rpg, Screen, Seat, View,
    icons::{colors, gauge_number},
    potions::{Need, Origin},
};
use discord_shared::{
    checks::failures::Failed,
    screens::{
        embeds,
        panels::{DANGER, SUCCESS},
    },
};
use entities_games::rpg_profile::Model as Player;
use guild_adventures::journeys::{
    DESTINATIONS, ENERGY, Encounter, Luck, Outcome, Stage, choose, leave, stage,
};
use guild_progression::{
    objectives::Objectives,
    players::{Playing, slots::Wears},
    quests::Objective,
    refusals::Stopped,
};

/// What `rpg:nav:` calls the screen.
pub const JOURNEY: &str = "travel";
const LEAVE: &str = "dest";
const CHOOSE: &str = "choice";
const LONGEST_BUTTON: usize = 80;

/// `false` for a button that isn't about the journeys.
pub async fn pressed(seat: &Seat<'_>, route: &Route<'_>) -> Result<bool, Failed> {
    match (route.action, route.part(0)) {
        ("nav", Some(JOURNEY)) => JourneyScreen.show(seat).await?,
        (LEAVE, at) => set_out(seat, at.unwrap_or_default()).await?,
        (CHOOSE, event_id) => {
            let rank = route.part(1).and_then(|rank| rank.parse().ok());
            let event_id = event_id.unwrap_or_default();
            match choose(seat, event_id, rank.unwrap_or(-1)).await {
                Ok(outcome) => {
                    seat.count(Objective::AdventuresCompleted, 1).await;
                    seat.show(Rpg::alone(seat, told(seat, &outcome))).await?;
                }
                Err(why) => seat.refuse(why).await?,
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

pub trait DestinationTexts {
    /// The destination a character keeps as `name`, in the language of the server; `name`
    /// itself when it is none of the game.
    fn destination_name(&self, name: &str) -> String;
}

impl DestinationTexts for Seat<'_> {
    fn destination_name(&self, name: &str) -> String {
        let known = DESTINATIONS.iter().find(|known| known.name == name);
        known.map_or_else(|| name.to_string(), |known| self.said(known.shown_name))
    }
}

/// Where the player may go, how long is left to wait, or what they ran into.
pub struct JourneyScreen;

impl Screen for JourneyScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let lang = seat.call.lang;
        if !seat.settings().rpg_enabled {
            let title = seat.said("rpg_travel_disabled_title");
            let why = seat.said("rpg_travel_disabled_desc");
            return Ok(Rpg::alone(seat, embeds::failure(lang, &title, why).await));
        }
        let traveller = seat.player().await?;
        Ok(match stage(seat, &traveller).await? {
            Stage::AtHome => departures(seat, &traveller).await?,
            Stage::OnTheWay { minutes_left } => {
                let name = traveller.travel_destination.as_deref().unwrap_or_default();
                let name = seat.destination_name(name);
                let minutes = minutes_left.to_string();
                let title = seat.said("rpg_travel_in_progress_title");
                let values = [("dest", name.as_str()), ("minutes", minutes.as_str())];
                let left = seat.said_with("rpg_travel_in_progress_desc", &values);
                Rpg::alone(seat, embeds::failure(lang, &title, left).await)
            }
            Stage::Uneventful => {
                let title = seat.said("rpg_travel_done_title");
                let quiet = seat.said("rpg_travel_done_desc");
                Rpg::alone(seat, embeds::success(lang, &title, quiet).await)
            }
            Stage::Met(encounter) => met(seat, encounter),
        })
    }
}

async fn departures(seat: &Seat<'_>, traveller: &Player) -> Result<View, DbErr> {
    let energy = gauge_number(i64::from(traveller.energy));
    let most = gauge_number(i64::from(traveller.most_energy(seat.settings())));
    let embed = Embed {
        title: seat.said("rpg_travel_start_title"),
        description: Some(seat.said("rpg_travel_start_desc")),
        color: colors::WILD,
        fields: vec![(
            seat.said("rpg_travel_field_energy_now"),
            format!("{energy} / {most}"),
            false,
        )],
        ..Embed::default()
    };
    let destinations = DESTINATIONS.iter().enumerate().map(|(at, destination)| {
        let id = Rpg::id(seat, LEAVE, &[&at.to_string()]);
        Button::new(Style::Primary, id, seat.said(destination.label))
    });
    let potions = if traveller.energy < ENERGY {
        seat.potions_row(Origin::Travel, Need::Energy).await?
    } else {
        None
    };
    Ok(View::of_embeds(vec![embed])
        .with_rows([Component::buttons(destinations.collect())])
        .with_rows(potions)
        .with_rows([Rpg::home_row(seat)]))
}

fn met(seat: &Seat<'_>, encounter: Encounter) -> View {
    let title = [
        ("emoji", encounter.emoji.as_str()),
        ("title", encounter.title.as_str()),
    ];
    let embed = Embed {
        title: seat.said_with("rpg_travel_event_title", &title),
        description: Some(encounter.description),
        color: colors::WILD,
        footer: Some(seat.said("rpg_travel_choose_action")),
        ..Embed::default()
    };
    let choices = encounter.choices.iter().enumerate();
    let buttons = choices.map(|(rank, (text, is_open))| {
        let id = Rpg::id(seat, CHOOSE, &[&encounter.event_id, &rank.to_string()]);
        let label = cut_text(text, LONGEST_BUTTON);
        Button::new(Style::Secondary, id, label).disabled(!is_open)
    });
    let buttons = Component::buttons(buttons.collect());
    View::of_embeds(vec![embed]).with_rows([buttons, Rpg::home_row(seat)])
}

/// Leaves for the destination at `at`; nothing for one that doesn't exist.
async fn set_out(seat: &Seat<'_>, at: &str) -> Result<(), Failed> {
    let at: Option<usize> = at.parse().ok();
    let Some(destination) = at.and_then(|at| DESTINATIONS.get(at)) else {
        return Ok(());
    };
    let lang = seat.call.lang;
    let traveller = seat.player().await?;
    if !traveller.is_traveling && traveller.health <= 0 {
        let why = seat.said("rpg_travel_low_hp_desc");
        let embed = embeds::failure(lang, &seat.said("rpg_travel_low_hp_title"), why).await;
        return seat.refuse_for_want(embed, Need::Health).await;
    }
    if !traveller.is_traveling && traveller.energy < ENERGY {
        let (cost, energy) = (ENERGY.to_string(), traveller.energy.to_string());
        let values = [("cost", cost.as_str()), ("energy", energy.as_str())];
        let why = seat.said_with("rpg_travel_low_energy_desc", &values);
        let title = seat.said("rpg_travel_energy_insufficient_title");
        let embed = embeds::failure(lang, &title, why).await;
        return seat.refuse_for_want(embed, Need::Energy).await;
    }
    if let Err(why) = leave(seat, &traveller, destination).await {
        return seat.refuse(why).await;
    }
    let minutes = destination.minutes.to_string();
    let name = seat.said(destination.shown_name);
    let values = [("dest", name.as_str()), ("time", minutes.as_str())];
    let told = seat.said_with("rpg_travel_bon_voyage_desc", &values);
    let title = seat.said("rpg_travel_bon_voyage_title");
    let embed = embeds::success(lang, &title, told).await;
    seat.show(Rpg::alone(seat, embed)).await
}

fn told(seat: &Seat<'_>, outcome: &Outcome) -> Embed {
    let luck = match outcome.luck {
        Luck::Usual => String::new(),
        Luck::Failure => seat.said("rpg_travel_critical_failure"),
        Luck::Success => seat.said("rpg_travel_critical_success"),
    };
    let title = [
        ("emoji", outcome.event_emoji.as_str()),
        ("title", outcome.event_title.as_str()),
    ];
    let choice = [
        ("choice", outcome.choice.as_str()),
        ("critical", luck.as_str()),
    ];
    let beside = |text: &str, value: String| (seat.said(text), value, true);
    let mut fields = vec![
        beside(
            "rpg_travel_field_hp_effect",
            format!("{:+} PV", outcome.health),
        ),
        beside(
            "rpg_travel_field_coin_effect",
            format!("{:+} 🪙", outcome.coins),
        ),
        beside("rpg_travel_field_xp", format!("{:+} XP", outcome.xp)),
    ];
    if let Some(title) = &outcome.title {
        let title = seat.said_with("rpg_title_obtained_value", &[("title", title)]);
        fields.push((seat.said("rpg_title_obtained_field"), title, false));
    }
    if let Some(level) = outcome.level {
        let level = level.to_string();
        let reached = seat.said_with("rpg_travel_levelup_value", &[("level", &level)]);
        fields.push((seat.said("rpg_travel_field_levelup"), reached, false));
    }
    Embed {
        title: seat.said_with("rpg_travel_resolution_title", &title),
        description: Some(seat.said_with("rpg_travel_resolution_desc", &choice)),
        color: if outcome.health < 0 { DANGER } else { SUCCESS },
        fields,
        ..Embed::default()
    }
}
