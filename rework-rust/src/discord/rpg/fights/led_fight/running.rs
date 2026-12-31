//! The fights under way. Each is kept in memory by its message, as in the bot: a restart ends
//! it without a trace. Its lock lets one turn be played at a time.
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use runique::prelude::{tokio::time::Instant, *};
use runique::translation::Lang;

use super::{
    super::{DEFEAT, FightTexts, VICTORY, report::Reported},
    drawing::Drawn,
};
use base_discord::requests::messages::{Embed, components::Component};
use discord_game_screens::{Seat, View};
use discord_shared::{
    calls::{ComponentCall, InteractionAddress},
    failures::Failed,
    language::said,
};
use guild_adventures::fights::{
    kinds::LedFight,
    outcome::Battle,
    potions::Flasks,
    turn_by_turn::{Action, Standing},
};
use guild_progression::players::Playing;
use guild_rpg::chance::SeededRng;

/// Without a click for that long, the fight stops.
const LONGEST_TURN: Duration = Duration::from_secs(60);
const LINES_AT_THE_END: usize = 4;
const FLED: u32 = 0xffa500;
const TIMED_OUT: u32 = 0x808080;

type Running = Arc<tokio::sync::Mutex<Fight>>;

static FIGHTS: LazyLock<Mutex<HashMap<String, Running>>> = LazyLock::new(Mutex::default);

fn fights() -> MutexGuard<'static, HashMap<String, Running>> {
    FIGHTS.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(super) struct Fight {
    battle: LedFight,
    log: Vec<String>,
    engine: AEngine,
    lang: Lang,
    /// Where the last click is answered. An address closes after a quarter of an hour, and a
    /// fight may last longer.
    // Bot: rpgPanelService.ts answered them all where the fight was opened: past that time,
    // the message no longer changed, not even to say who won.
    address: InteractionAddress,
    deadline: Instant,
    /// The buttons closed, and the way back: what a fight nobody finishes ends with.
    closing: Vec<Component>,
    is_over: bool,
}

impl Fight {
    pub(super) fn is_running_on(message_id: &str) -> bool {
        fights().contains_key(message_id)
    }

    /// Shows the fight in the message, and waits for the first action.
    pub(super) async fn open(
        seat: &Seat<'_>,
        message_id: String,
        battle: LedFight,
    ) -> Result<(), Failed> {
        let deadline = Instant::now() + LONGEST_TURN;
        let mut fight = Self {
            battle,
            log: Vec::new(),
            engine: seat.engine().clone(),
            lang: seat.call.lang,
            address: seat.call.address().clone(),
            deadline,
            closing: Vec::new(),
            is_over: false,
        };
        // Before it is shown: the first click may come at once.
        let view = fight.drawn(seat).await?;
        let running = Arc::new(tokio::sync::Mutex::new(fight));
        fights().insert(message_id.clone(), Arc::clone(&running));
        if let Err(failure) = seat.show(view).await {
            fights().remove(&message_id);
            return Err(failure);
        }
        tokio::spawn(stop_in_time(message_id, running, deadline));
        Ok(())
    }

    /// The fight as it stands.
    async fn drawn(&mut self, seat: &Seat<'_>) -> Result<View, DbErr> {
        let potions = self.count_potions(seat).await?;
        let picture = self.battle.picture(seat, &self.log);
        let buttons = self.battle.buttons(seat, potions, false);
        Ok(View::of_embeds(vec![picture]).with_rows(buttons))
    }

    /// Counts what they may drink, and keeps the buttons that would close the fight now.
    async fn count_potions(&mut self, seat: &Seat<'_>) -> Result<i32, DbErr> {
        let potions = self.battle.character().healing_potions(seat.db()).await?;
        let potions = potions.iter().map(|(count, _)| count).sum();
        self.closing = self.battle.buttons(seat, potions, true);
        self.closing.push(seat.back_row(false));
        Ok(potions)
    }

    /// Plays the turn; `None` when the click changed nothing.
    async fn turn(&mut self, seat: &Seat<'_>, action: &str) -> Result<Option<Standing>, DbErr> {
        let potion = if action == "potion" {
            self.battle.character().drink_weakest(seat.db()).await?
        } else {
            None
        };
        let action = match action {
            "attack" => Action::Attack,
            "defend" => Action::Defend,
            "potion" => Action::Drink(potion.as_ref()),
            other => match other.strip_prefix("skill_") {
                Some(id) => Action::Use(id),
                None => return Ok(None),
            },
        };
        let played = self
            .battle
            .bout
            .play(&action, &mut SeededRng::unguessable());
        let Some((events, standing)) = played else {
            return Ok(None);
        };
        let told = events.iter().map(|event| self.battle.told(seat, event));
        self.log.extend(told);
        Ok(Some(standing))
    }

    /// Writes how the fight ended, and tells it.
    async fn end(&mut self, seat: &Seat<'_>, end: End) -> Result<(), Failed> {
        // The buttons as the last action left them.
        self.count_potions(seat).await?;
        let battle = &self.battle;
        let foe = battle.creature();
        let (own_gauge, foe_gauge) = (battle.own_gauge(seat), battle.foe_gauge(seat));
        let log = self.log[self.log.len().saturating_sub(LINES_AT_THE_END)..].join("\n");
        let values = [
            ("emoji", foe.emoji.as_str()),
            ("name", foe.name.as_str()),
            ("playerBar", own_gauge.as_str()),
            ("monsterBar", foe_gauge.as_str()),
            ("log", log.as_str()),
        ];
        let (title, text, color) = match end {
            End::Won => ("rpg_fight_victory_title", "rpg_fight_victory_desc", VICTORY),
            End::Lost => ("rpg_fight_defeat_title", "rpg_fight_defeat_desc", DEFEAT),
            End::Fled => ("rpg_fight_fled_title", "rpg_fight_fled_desc", FLED),
        };
        let mut embed = Embed {
            title: seat.said_with(title, &values),
            description: Some(seat.said_with(text, &values)),
            color,
            ..Embed::default()
        };
        let mut sale = None;
        match end {
            End::Won => {
                let spoils = battle.won(seat).await?;
                embed.fields = battle.figures(seat, &spoils, Some("🪙"));
                sale = battle.celebrate(seat, &spoils, &mut embed).await;
            }
            End::Lost => {
                let spoils = battle.lost(seat).await?;
                embed.fields = battle.figures(seat, &spoils, None);
                embed.fields.extend(seat.level_reached(spoils.level));
            }
            End::Fled => battle.left(seat.db()).await?,
        }
        let mut rows = std::mem::take(&mut self.closing);
        // The loot is sold from above the way back.
        let back = rows.pop();
        rows.extend(sale.into_iter().chain(back));
        seat.show(View::of_embeds(vec![embed]).with_rows(rows))
            .await
    }

    /// Stops a fight whose player went away.
    async fn time_out(&mut self) -> Result<(), Failed> {
        self.battle.left(&self.engine.db).await?;
        let embed = Embed {
            title: said(self.lang, "rpg_fight_timeout_title"),
            description: Some(said(self.lang, "rpg_fight_timeout_desc")),
            color: TIMED_OUT,
            ..Embed::default()
        };
        let rows = std::mem::take(&mut self.closing);
        let view = View::of_embeds(vec![embed]).with_rows(rows);
        self.address.edit_answer(&view.into_message().await).await?;
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum End {
    Won,
    Lost,
    Fled,
}

/// Plays what the player pressed. A fight that is no longer kept answers nothing: Discord
/// says the button failed.
pub(in crate::fights) async fn play(
    seat: &Seat<'_>,
    pressed: &ComponentCall,
    action: &str,
) -> Result<(), Failed> {
    let Some(message_id) = pressed.message.as_ref().map(|shown| shown.id.to_string()) else {
        return Ok(());
    };
    let running = fights().get(&message_id).cloned();
    let Some(running) = running else {
        return Ok(());
    };
    if !pressed.has_begun() {
        pressed.update_later().await?;
    }
    let mut fight = running.lock().await;
    if fight.is_over {
        return Ok(());
    }
    fight.address = pressed.address().clone();
    fight.deadline = Instant::now() + LONGEST_TURN;

    let end = if action == "flee" {
        End::Fled
    } else {
        let standing = fight.turn(seat, action).await?;
        match standing {
            None => return Ok(()),
            Some(Standing::GoesOn) => {
                let view = fight.drawn(seat).await?;
                return seat.show(view).await;
            }
            Some(Standing::Won) => End::Won,
            Some(Standing::Lost) => End::Lost,
        }
    };
    // Whatever comes next, it isn't fought twice.
    fight.is_over = true;
    fights().remove(&message_id);
    fight.end(seat, end).await
}

/// Waits until a turn lasts too long, or the fight is over.
async fn stop_in_time(message_id: String, running: Running, mut deadline: Instant) {
    loop {
        tokio::time::sleep_until(deadline).await;
        let mut fight = running.lock().await;
        if fight.is_over {
            return;
        }
        if fight.deadline > Instant::now() {
            deadline = fight.deadline;
            continue;
        }
        fight.is_over = true;
        fights().remove(&message_id);
        if let Err(error) = fight.time_out().await {
            tracing::error!(%error, "combat abandonné mal refermé");
        }
        return;
    }
}
