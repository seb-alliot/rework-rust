//! The forms of the game that no model holds: a file, and actions with a field. `kept` is
//! what the page knows of a thing and its form has no field for, or has one that is turned
//! off: what is sent goes over it.

use form_shared::page_form::{
    Sent::{Json, JsonFile, Number, Toggle, ToggleIfShown, Words},
    page_form,
};

pub const KEPT: &str = "kept";

page_form!(
    /// The creatures of a file, as the export writes them.
    BestiaryFile,
    "bestiary_file",
    &[("bestiary", JsonFile)],
);

page_form!(
    /// What the players, or their teams, reach to be rewarded.
    GameQuestDetails,
    "game_quest_details",
    &[
        (KEPT, Json),
        ("emoji", Words),
        ("name", Words),
        ("description", Words),
        ("scope", Words),
        ("teamMode", Words),
        ("objective", Words),
        ("target", Number),
        ("windowHours", Number),
        ("rewardXp", Number),
        ("rewardCoins", Number),
        ("rewardClanPoints", Number),
        ("repeatable", ToggleIfShown),
        ("enabled", Toggle),
    ],
);

page_form!(
    /// The player a title is given to.
    TitleGift,
    "title_gift",
    &[("userId", Words)],
);

page_form!(
    /// Starts the board of the tower again.
    TowerSeason,
    "tower_season",
    &[("resetMilestones", Toggle)],
);
