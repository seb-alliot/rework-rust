//! The campaign and the quests, and what a player earns each day by asking.
mod campaign;
mod earnings;
pub mod listed;
mod quests;

pub use self::{campaign::CampaignScreen, quests::QuestsScreen};

use discord_game_screens::{Route, Screen, Seat};
use discord_shared::checks::failures::Failed;

/// What `rpg:nav:` calls them.
pub const CAMPAIGN: &str = "campaign";
pub const QUESTS: &str = "quests";

/// `false` for a button that is about none of them.
pub async fn pressed(seat: &Seat<'_>, route: &Route<'_>) -> Result<bool, Failed> {
    match (route.action, route.part(0)) {
        ("nav", Some(CAMPAIGN)) => CampaignScreen.show(seat).await?,
        ("nav", Some(QUESTS)) => QuestsScreen.show(seat).await?,
        ("daily", _) => earnings::claim(seat).await?,
        ("work", _) => earnings::work(seat).await?,
        _ => return Ok(false),
    }
    Ok(true)
}
