//! A climb: one message, drawn again at every step.
pub mod ending;
mod fight;
mod found;
mod gear;
mod map_picture;
mod mini_map;
pub mod names;
mod notices;
mod page;
mod people;
mod prep;
mod status;
mod ways;

use base_discord::requests::messages::components::Component;
use discord_game_screens::{Route, Screen, Seat, View, icons::colors};
use discord_shared::checks::failures::Failed;
use guild_economy::tower::climbs::{Acted, Ascent, Climbing, Found, UnderWay};
use guild_progression::refusals::{Refusal, Stopped};
use guild_rpg::tower::engine::{Action, state::Phase};

use self::{
    ending::LeaveScreen,
    names::TowerNames,
    notices::NoticeTexts,
    page::{ACT, ASK_TO_LEAVE, Page},
    prep::{GO, PREPARE, PrepScreen},
};
use crate::home::{current, look::TowerLook, sheet::Sheet};

/// Back to the climb, where it was.
pub const RESUME: &str = "run";
/// Gets ready for a climb: every one starts there but those of the day and of the clans.
pub const ENTER: &str = "enter";
pub const DAILY: &str = "daily";
pub const CLAN: &str = "clan";
const LEAVE: &str = "quit";

/// The places a choice may have in a row.
const PLACES: usize = 5;

/// `false` for a button that isn't about a climb.
pub async fn pressed(seat: &Seat<'_>, route: &Route<'_>) -> Result<bool, Failed> {
    match route.action {
        RESUME => current::show(seat, "").await?,
        ENTER => PrepScreen::default().show(seat).await?,
        PREPARE => {
            let screen = PrepScreen {
                skills: mask(route, 0),
                heats: mask(route, 1),
            };
            screen.show(seat).await?;
        }
        GO => {
            let ascent = Ascent::Classic {
                skill_mask: mask(route, 0),
                heat_mask: mask(route, 1),
            };
            enter(seat, ascent).await?;
        }
        DAILY => enter(seat, Ascent::Daily).await?,
        CLAN => enter(seat, Ascent::Clan).await?,
        ACT => {
            let action = route.part(1).and_then(action_of);
            if let (Some(version), Some(action)) = (version(route), action) {
                act(seat, version, &action).await?;
            }
        }
        ASK_TO_LEAVE => ask_to_leave(seat, version(route)).await?,
        LEAVE => match seat.leave(version(route).unwrap_or_default()).await {
            Ok(settled) => ending::show(seat, &settled, "").await?,
            Err(why) => current::show_refused(seat, why).await?,
        },
        _ => return Ok(false),
    }
    Ok(true)
}

/// A choice made of bits: nothing is chosen when it can't be read.
fn mask(route: &Route<'_>, at: usize) -> i32 {
    Ord::max(0, route.number(at))
}

fn version(route: &Route<'_>) -> Option<i32> {
    route.part(0)?.parse().ok()
}

/// What the code of a button plays, `None` for one nobody knows.
fn action_of(code: &str) -> Option<Action> {
    Some(match code {
        "atk" => Action::Attack,
        "def" => Action::Defend,
        "pot" => Action::Potion,
        "eq" => Action::Equip,
        "ds" => Action::Discard,
        "ml" => Action::Leave,
        "fl" => Action::Flee,
        "rr" => Action::Reroll,
        "hi" => Action::Hire,
        "au" => Action::Auto,
        "py" => Action::Pay,
        "fc" => Action::Force,
        "dk" => Action::Drink,
        "dn" => Action::Donate,
        "re" => Action::Reveal,
        _ => {
            if let Some(skill) = code.strip_prefix("s-") {
                return Some(Action::Skill(skill.to_string()));
            }
            let (kind, place) = code.split_at_checked(1)?;
            let place = place
                .parse::<usize>()
                .ok()
                .filter(|place| *place < PLACES)?;
            match kind {
                "d" => Action::Door(place),
                "b" => Action::Bless(place),
                "m" => Action::Buy(place),
                "e" => Action::Event(place),
                "l" => Action::Learn(place),
                _ => return None,
            }
        }
    })
}

async fn enter(seat: &Seat<'_>, ascent: Ascent) -> Result<(), Failed> {
    match seat.enter(ascent).await {
        Ok(climb) => ClimbScreen { climb: &climb }.show(seat).await,
        Err(why) => current::show_refused(seat, why).await,
    }
}

async fn act(seat: &Seat<'_>, version: i32, action: &Action) -> Result<(), Failed> {
    let acted = match seat.act(version, action).await {
        Ok(acted) => acted,
        Err(why) => return current::show_refused(seat, why).await,
    };
    let Acted {
        climb,
        settled,
        discovered,
    } = acted;
    // A trapped room met for the first time joins the guide, and is told.
    let rooms = discovered.into_iter().map(|room| seat.trapped_room(room));
    let rooms: Vec<String> = rooms.collect();
    let note = if rooms.is_empty() {
        String::new()
    } else {
        seat.told("tower_guide_discovered", &[("rooms", &rooms.join(", "))])
    };
    match (settled, climb) {
        (Some(settled), _) => ending::show(seat, &settled, &note).await,
        (None, Some(climb)) => ClimbScreen { climb: &climb }.show_after(seat, &note).await,
        (None, None) => Ok(()),
    }
}

async fn ask_to_leave(seat: &Seat<'_>, version: Option<i32>) -> Result<(), Failed> {
    let why = match seat.climb().await {
        Ok(Found::UnderWay(climb)) if Some(climb.run.version) == version => {
            if climb.climb.phase != Phase::Combat {
                return LeaveScreen { climb: &climb }.show(seat).await;
            }
            Refusal::of("tower_refused_in_combat", &[]).into()
        }
        // Bot: it was settled there, and how it ended was never shown.
        Ok(Found::Expired(settled)) => return ending::show(seat, &settled, "").await,
        Ok(_) => Refusal::of("tower_refused_stale", &[]).into(),
        Err(error) => Stopped::Database(error),
    };
    current::show_refused(seat, why).await
}

/// The climb where it is: what it asks for depends on its phase.
pub struct ClimbScreen<'a> {
    pub climb: &'a UnderWay,
}

impl Screen for ClimbScreen<'_> {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let page = Page::of(seat, self.climb);
        let mut sheet = Sheet::new(colors::COMBAT);
        sheet.lines(&status::status(&page));
        let notice = page.climb.notice.as_ref();
        if let Some(notice) = notice.and_then(|notice| seat.notice(notice)) {
            sheet.text(&format!("> {notice}"));
        }
        sheet.separator();
        let rows = rows(&page, &mut sheet).await;
        Ok(sheet.into_view(rows))
    }
}

/// What the phase shows, and its buttons. A climb without what its phase is about only
/// leaves the way out.
async fn rows(page: &Page<'_>, sheet: &mut Sheet) -> Vec<Component> {
    let climb = page.climb;
    let rows = match climb.phase {
        Phase::Doors => Some(ways::draw(page, sheet).await),
        Phase::Entry => match &climb.map {
            Some(place) => Some(ways::entrances(page, place, sheet).await),
            None => None,
        },
        Phase::Combat => {
            let foe = climb.encounter.as_ref();
            foe.map(|foe| fight::draw(page, foe, sheet))
        }
        Phase::Loot => {
            let found = climb.pending_loot.as_ref();
            found.map(|found| found::loot(page, found, sheet))
        }
        Phase::Toll => {
            let place = climb.map.as_ref();
            place.map(|place| people::toll(page, place, sheet))
        }
        Phase::Event => climb
            .event
            .map(|event| people::event(page, event.id, sheet)),
        Phase::Blessing => Some(found::blessings(page, sheet)),
        Phase::Merchant => Some(found::merchant(page, sheet)),
        Phase::Mercenary => Some(people::mercenary(page, sheet)),
        Phase::Mentor => Some(people::mentor(page, sheet)),
        Phase::Oracle => Some(people::oracle(page, sheet)),
        Phase::Fountain => Some(people::fountain(page, sheet)),
    };
    rows.unwrap_or_else(|| vec![page.controls()])
}
