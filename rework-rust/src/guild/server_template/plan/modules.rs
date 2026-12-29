//! The modules of the plan, turned on after the channels.
use super::{Item, Name, building::module};

pub static MODULES: [Item; 8] = [
    // The page names the modules itself: these names are for those it doesn't know.
    module(
        "module.tickets",
        "tickets",
        Some("tickets.category"),
        Name::Own("Tickets"),
    ),
    module(
        "module.leveling",
        "leveling",
        Some("bots.level"),
        Name::OfBot("y3_template_leveling"),
    ),
    module(
        "module.economy",
        "economy",
        Some("bots.rpg"),
        Name::OfBot("y3_template_economy"),
    ),
    module(
        "module.starboard",
        "starboard",
        Some("fun.starboard"),
        Name::Own("Starlight"),
    ),
    module(
        "module.auto_thread",
        "auto_thread",
        Some("text.media"),
        Name::OfBot("y3_template_auto_thread"),
    ),
    module(
        "module.nickname_moderation",
        "nickname_moderation",
        None,
        Name::OfBot("y3_template_nickname"),
    ),
    module("module.automod", "automod", None, Name::Own("AutoMod")),
    module(
        "module.channel_health",
        "channel_health",
        Some("staff.log"),
        Name::OfBot("y3_template_health"),
    ),
];
