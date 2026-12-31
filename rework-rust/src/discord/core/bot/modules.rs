//! The modules written in Rust. Adding one here is all it takes for the bot to know it.
use discord_shared::module::Module;

pub static MODULES: [&Module; 53] = [
    &discord_general_commands::MODULE,
    &discord_absences::MODULE,
    &discord_analytics::MODULE,
    &discord_auto_responses::MODULE,
    &discord_automod::MODULE,
    &discord_birthdays::MODULE,
    &discord_bump_reminder::MODULE,
    &discord_channel_management::MODULE,
    &discord_confessions::MODULE,
    &discord_double_accounts::MODULE,
    &discord_drops::MODULE,
    &discord_economy::MODULE,
    &discord_events::MODULE,
    &discord_fun::MODULE,
    &discord_giveaways::MODULE,
    &discord_leveling::MODULE,
    &discord_logs::MODULE,
    &discord_lotteries::MODULE,
    &discord_market::MODULE,
    &discord_nickname_moderation::MODULE,
    &discord_prestige::COMMANDS,
    &discord_prestige::MODULE,
    &discord_profiles::MODULE,
    &discord_raid_protection::MODULE,
    &discord_reaction_roles::MODULE,
    &discord_regulation::MODULE,
    &discord_reminders::MODULE,
    &discord_reputation::MODULE,
    // Before `/rpg`: the button of the raid would be taken for one of its own.
    &discord_tower::MODULE,
    &discord_rpg::MODULE,
    &discord_rpg::QUESTS,
    &discord_sanctions::MODULE,
    &discord_security_verification::MODULE,
    &discord_server_tools::MODULE,
    &discord_meetings::MODULE,
    &discord_evaluations::MODULE,
    &discord_channel_health::MODULE,
    &discord_channel_links::MODULE,
    &discord_clans::MODULE,
    &discord_clans::BETS,
    &discord_seasons::MODULE,
    &discord_setup::MODULE,
    &discord_simulation::MODULE,
    &discord_staff::DIRECTORY,
    &discord_staff_server::MODULE,
    &discord_starboard::MODULE,
    &discord_suggestions::MODULE,
    &discord_temp_voice::MODULE,
    &discord_tickets::MODULE,
    &discord_welcome::MODULE,
    &discord_wellbeing::MODULE,
    &discord_wiki::MODULE,
    &discord_workflows::MODULE,
];

/// The first of what the modules declare in `table` that `is_it`, with its module.
pub fn one_of<T>(
    table: fn(&Module) -> &'static [T],
    is_it: impl Fn(&T) -> bool,
) -> Option<(&'static Module, &'static T)> {
    MODULES.iter().find_map(|module| {
        let found = table(module).iter().find(|declared| is_it(declared))?;
        Some((*module, found))
    })
}
