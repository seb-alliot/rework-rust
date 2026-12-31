//! Following a creature, or leaving its track.
use runique::chrono::TimeDelta;

use super::BestiaryScreen;
use base_discord::requests::messages::components::{Button, Style};
use discord_game_screens::{Panel, Rpg, Seat};
use guild_adventures::fights::{
    creatures::{Prey, Wilds},
    tolls::{Toll, Waited},
};
use guild_progression::{players::Playing, refusals::Stopped};

pub(super) const START: &str = "track";
pub(super) const STOP: &str = "untrack";
/// The screen the button is on, which comes back afterwards.
pub(super) const FROM_LIST: &str = "list";
pub(super) const FROM_SHEET: &str = "entry";

pub(super) trait Tracks {
    /// Starts or stops tracking a creature, from the screen `origin` and with the list as it
    /// was left.
    fn track_button(
        &self,
        creature_id: &str,
        is_tracked: bool,
        origin: &str,
        list: BestiaryScreen,
    ) -> Button;

    /// Tracks a creature, or none any more, and says what it changes.
    fn follow(
        &self,
        creature_id: Option<&str>,
    ) -> impl Future<Output = Result<String, Stopped>> + Send;
}

impl Tracks for Seat<'_> {
    fn track_button(
        &self,
        creature_id: &str,
        is_tracked: bool,
        origin: &str,
        list: BestiaryScreen,
    ) -> Button {
        let (style, action, label) = if is_tracked {
            (Style::Secondary, STOP, "rpg_track_stop_btn")
        } else {
            (Style::Danger, START, "rpg_track_start_btn")
        };
        let page = list.page.to_string();
        let rest = [creature_id, origin, list.filter.written(), &page];
        Button::new(style, Rpg::id(self, action, &rest), self.said(label))
    }

    async fn follow(&self, creature_id: Option<&str>) -> Result<String, Stopped> {
        let Some(creature_id) = creature_id else {
            self.track(None).await?;
            return Ok(self.said("rpg_track_stopped_note"));
        };
        let level = self.player().await?.level;
        let creature = self.creature(creature_id).await?;
        let Some(creature) = creature.filter(|creature| creature.may_be_tracked_at(level)) else {
            return Ok(self.said("rpg_hunt_refused_desc"));
        };
        self.track(Some(&creature.id)).await?;
        let toll = Toll::of_hunt(self.settings());
        let wait = toll.whole_wait();
        // A wait is written as a second at least.
        let wait = if wait > TimeDelta::zero() {
            wait.written()
        } else {
            "0s".to_string()
        };
        let energy = toll.energy.to_string();
        let values = [
            ("name", creature.name.as_str()),
            ("energy", energy.as_str()),
            ("cooldown", wait.as_str()),
        ];
        Ok(self.said_with("rpg_track_started_note", &values))
    }
}
