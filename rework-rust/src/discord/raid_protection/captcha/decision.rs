//! Whether who arrives goes through the captcha. Shield comes before the settings: from
//! level 3 everybody does, and at levels 2 and 1 they are held without a challenge until
//! the alert is over.
// Bot: captchaTrigger.ts.
use runique::{chrono::TimeDelta, prelude::tracing};

use base_database::db::now;
use base_discord::server_content::server::{self, Member};
use base_writing::format::created_at_of_id;
use entities_protection::raid_protection_config::Model as Settings;
use guild_raid_protection::shield::{Level, has_captcha};

/// The score a profile is suspected from.
const SUSPECTED_FROM: u32 = 3;

/// Discord's own mark on the accounts that send spam.
const SPAMMER: u64 = 1 << 20;
/// Discord's marks on a member whose name, profile or server tag its AutoMod blocks.
const BLOCKED: u64 = (1 << 7) | (1 << 8) | (1 << 10);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    LetIn,
    Challenged,
    /// Behind the role, without a challenge for now.
    Held,
}

/// Shield as high as `level`, or higher, on a server whose captcha can work.
fn is_raised_to(settings: &Settings, level: i32) -> bool {
    has_captcha(settings) && Level::of(settings).number() <= level
}

fn is_raid_answered_by_it(settings: &Settings) -> bool {
    settings.raid_mode_active && settings.anti_raid_action == "CAPTCHA"
}

/// Whether some of those who arrive go through the captcha, even where it is turned off.
pub fn is_in_force(settings: &Settings) -> bool {
    settings.captcha_enabled || is_raid_answered_by_it(settings) || is_raised_to(settings, 3)
}

pub async fn on_arrival(settings: &Settings, member: &Member) -> Decision {
    if is_raised_to(settings, 2) {
        return Decision::Held;
    }
    if !is_in_force(settings) {
        return Decision::LetIn;
    }
    let is_forced = is_raised_to(settings, 3) || is_raid_answered_by_it(settings);
    let is_challenged = is_forced
        || match settings.captcha_trigger.as_str() {
            "AUTO" => settings.raid_mode_active,
            "SMART" => settings.raid_mode_active || is_suspected(settings, member).await,
            _ => true,
        };
    if is_challenged {
        Decision::Challenged
    } else {
        Decision::LetIn
    }
}

/// Never who the staff let in by hand.
async fn is_suspected(settings: &Settings, member: &Member) -> bool {
    let approved = settings.account_age_whitelist.as_deref();
    let user_id = member.id();
    if approved.is_some_and(|ids| ids.iter().any(|id| id == user_id)) {
        return false;
    }
    // The event leaves some of Discord's marks out.
    let guild_id = settings.guild_id.as_str();
    match server::ask_member(guild_id, user_id).await {
        Ok(Some(member)) => score_of(&member) >= SUSPECTED_FROM,
        Ok(None) => false,
        Err(error) => {
            tracing::warn!(%error, guild_id, user_id, "profil jugé sans ses signalements");
            score_of(member) >= SUSPECTED_FROM
        }
    }
}

/// Each sign is weak alone: together they tell an account made to be thrown away.
fn score_of(member: &Member) -> u32 {
    let user = &member.user;
    let age = created_at_of_id(&user.id).map_or(TimeDelta::MAX, |created_at| now() - created_at);
    let is_young = age < TimeDelta::days(30);
    let name = user.username.to_lowercase();
    let is_digit = |letter: char| letter.is_ascii_digit();
    let is_consonant = |letter: char| letter.is_ascii_lowercase() && !"aeiouy".contains(letter);

    let of_age = match age {
        age if age < TimeDelta::days(1) => 3,
        age if age < TimeDelta::days(7) => 2,
        age if age < TimeDelta::days(30) => 1,
        _ => 0,
    };
    let of_picture = match (&user.avatar, is_young) {
        (Some(_), _) => 0,
        (None, true) => 2,
        (None, false) => 1,
    };
    let has_shown_name = user.global_name.as_deref().is_some_and(|it| !it.is_empty());
    let signs = [
        (user.public_flags & SPAMMER != 0, 5),
        (member.flags & BLOCKED != 0, 3),
        (ends_in_digits(&name) || has_run(&name, is_digit), 1),
        (has_run(&name, is_consonant), 1),
        (!has_shown_name && is_young, 1),
    ];
    let seen = signs.iter().filter(|(is_there, _)| *is_there);
    of_age + of_picture + seen.map(|(_, points)| points).sum::<u32>()
}

/// A word, then four digits at least and nothing else.
fn ends_in_digits(name: &str) -> bool {
    let word = name.trim_end_matches(|letter: char| letter.is_ascii_digit());
    let is_of_word = |letter: char| letter.is_ascii_lowercase() || matches!(letter, '.' | '_');
    !word.is_empty() && word.chars().all(is_of_word) && name.len() - word.len() >= 4
}

/// Six of them in a row.
fn has_run(name: &str, is_one: impl Fn(char) -> bool) -> bool {
    name.split(|letter| !is_one(letter))
        .any(|run| run.len() >= 6)
}
