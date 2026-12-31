//! What Kotbo can set at once to go on after the bots of the server. Only for a feature
//! with a trace there: MEE6 without a role of level is no reason to propose a curve.
use runique::translation::{t, tf};

use super::{Finding, Work};
use crate::bots::{
    DetectedBot, KnownBot,
    profiles::{LevelingProfile, TicketProfile},
};

const LEVELS: &str = "leveling";
const TICKETS: &str = "tickets";

/// The bots whose ranking Kotbo can import, as `guild_leveling` reads them.
const RANKINGS: [&str; 4] = ["mee6", "draftbot", "lurkr", "tatsu"];

/// One of each at the most: the first bot found.
pub fn find(bots: &[DetectedBot]) -> Vec<Finding> {
    let levels = bots.iter().find_map(|bot| {
        let known = bot.known?;
        Some(of_levels(known, known.leveling?, evidence(bot, LEVELS)?))
    });
    let tickets = bots.iter().find_map(|bot| {
        let known = bot.known?;
        Some(of_tickets(known, known.tickets?, evidence(bot, TICKETS)?))
    });
    levels.into_iter().chain(tickets).collect()
}

fn evidence<'a>(bot: &'a DetectedBot, feature: &str) -> Option<&'a str> {
    let mut active = bot.active_features.iter();
    let found = active.find(|active| active.feature == feature)?;
    Some(&found.evidence)
}

fn of_levels(bot: &KnownBot, profile: &'static LevelingProfile, evidence: &str) -> Finding {
    let next = if RANKINGS.contains(&bot.key) {
        tf("api.migration_levels_import", &[bot.label])
    } else {
        t("api.migration_levels_lost").into_owned()
    };
    let source = t(profile.source);
    let told = [bot.label, evidence, &source, &next];
    Finding {
        key: format!("preset:leveling:{}", profile.key),
        feature: LEVELS,
        title: tf("api.migration_levels_title", &[bot.label]),
        detail: tf("api.migration_levels_detail", &told),
        action: Some(tf("api.migration_levels_action", &[t(profile.label)])),
        entities: Vec::new(),
        payload: None,
        work: Some(Work::Levels(profile)),
    }
}

fn of_tickets(bot: &KnownBot, profile: &'static TicketProfile, evidence: &str) -> Finding {
    let count = profile.subjects.len().to_string();
    let (source, label) = (t(profile.source), t(profile.label));
    let told = [bot.label, evidence, &source, &count];
    Finding {
        key: format!("preset:tickets:{}", profile.key),
        feature: TICKETS,
        title: tf("api.migration_tickets_ready_title", &[bot.label]),
        detail: tf("api.migration_tickets_ready_detail", &told),
        action: Some(tf(
            "api.migration_tickets_ready_action",
            &[count.as_str(), &label],
        )),
        entities: Vec::new(),
        payload: None,
        work: Some(Work::Tickets(profile)),
    }
}
