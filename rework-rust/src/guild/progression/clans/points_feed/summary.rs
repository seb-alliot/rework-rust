//! A burst of movements in a single message: a block for each clan, with its
//! total, then each origin and its members. What doesn't fit is counted.
use std::cmp::Reverse;

use runique::prelude::*;
use runique::translation::Lang;

use super::{
    Movement,
    lines::{LONGEST, clan_name, holder, number, origin, signed},
};
use base_writing::sent_values::length;

const LONGEST_NAME: usize = 80;
/// Each clan shows one origin at least.
const SMALLEST_BLOCK: usize = 120;
/// Kept for the line that counts the clans left out.
const LAST_LINE: usize = 40;

/// Totals under a name, in the order they were first met.
struct Totals<'a, T>(Vec<(&'a str, T)>);

impl<'a, T: Default> Totals<'a, T> {
    fn of(&mut self, name: &'a str) -> &mut T {
        let place = self.0.iter().position(|(known, _)| *known == name);
        let place = place.unwrap_or_else(|| {
            self.0.push((name, T::default()));
            self.0.len() - 1
        });
        &mut self.0[place].1
    }
}

impl<T> Default for Totals<'_, T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

#[derive(Default)]
struct Origin<'a> {
    total: i64,
    members: Totals<'a, i64>,
}

#[derive(Default)]
struct Clan<'a> {
    total: i64,
    origins: Totals<'a, Origin<'a>>,
}

struct Part {
    text: String,
    is_member: bool,
    /// Beside the one before, instead of under it.
    is_beside: bool,
}

pub(super) fn written(
    lang: &Lang,
    movements: &[Movement],
    names: &HashMap<String, String>,
    uncounted: usize,
) -> String {
    let mut clans: Totals<Clan> = Totals::default();
    for movement in movements {
        let clan = clans.of(&movement.clan_id);
        clan.total += movement.amount;
        let origin = clan.origins.of(movement.source);
        origin.total += movement.amount;
        *origin.members.of(&movement.user_id) += movement.amount;
    }
    let mut clans = clans.0;
    clans.sort_by_key(|(_, clan)| Reverse(clan.total));

    let counted = |count: usize| number(lang, i64::try_from(count).unwrap_or(i64::MAX));
    let mut message = lang
        .get("bot.x3_clanfeed_summary_header")
        .replace("{total}", &counted(movements.len() + uncounted));
    if uncounted > 0 {
        let left_out = lang.get("bot.x3_clanfeed_summary_undetailed");
        message.push(' ');
        message.push_str(&left_out.replace("{count}", &counted(uncounted)));
    }

    let titles: Vec<String> = clans
        .iter()
        .map(|(clan_id, clan)| {
            let name = names.get(*clan_id).map_or_else(
                || lang.get("bot.x3_clanfeed_deleted_clan").to_string(),
                |name| clan_name(name, LONGEST_NAME),
            );
            format!("**{name} · {}**", signed(lang, clan.total))
        })
        .collect();
    let titles_length: usize = titles.iter().map(|title| length(title) + 3).sum();
    let left = LONGEST.saturating_sub(length(&message) + titles_length + LAST_LINE);
    let room = Ord::max(SMALLEST_BLOCK, left / Ord::max(1, clans.len()));

    let more_clans = |count: usize| {
        let text = lang.get("bot.x3_clanfeed_more_clans");
        format!("\n\n{}", text.replace("{count}", &count.to_string()))
    };
    let count = clans.len();
    let mut shown = 0;
    for ((_, clan), title) in clans.into_iter().zip(titles) {
        let block = format!("\n\n{title}\n{}", fitted(lang, &parts(lang, clan), room));
        let after = count - shown - 1;
        let tail = if after > 0 {
            length(&more_clans(after))
        } else {
            0
        };
        if length(&message) + length(&block) + tail > LONGEST {
            break;
        }
        message.push_str(&block);
        shown += 1;
    }
    if shown < count {
        message.push_str(&more_clans(count - shown));
    }
    message
}

fn parts(lang: &Lang, clan: Clan<'_>) -> Vec<Part> {
    let mut parts = Vec::new();
    let mut origins = clan.origins.0;
    origins.sort_by_key(|(_, origin)| Reverse(origin.total));
    for (source, from) in origins {
        parts.push(Part {
            text: format!("{} · `{}`", origin(lang, source), signed(lang, from.total)),
            is_member: false,
            is_beside: false,
        });
        let mut members = from.members.0;
        members.sort_by_key(|(_, amount)| Reverse(*amount));
        for (place, (user_id, amount)) in members.into_iter().enumerate() {
            parts.push(Part {
                text: format!("{} `{}`", holder(lang, user_id), signed(lang, amount)),
                is_member: true,
                is_beside: place > 0,
            });
        }
    }
    parts
}

/// The block of a clan, cut between two parts: half a mention would show as
/// plain text. Only the members left out are counted.
fn fitted(lang: &Lang, parts: &[Part], longest: usize) -> String {
    let left_out = |count: usize| {
        if count == 0 {
            return String::new();
        }
        let text = lang.get("bot.x3_clanfeed_more_members");
        format!("\n{}", text.replace("{count}", &count.to_string()))
    };
    let members = parts.iter().filter(|part| part.is_member).count();
    let mut block = String::new();
    let mut shown = 0;
    for part in parts {
        let between = match (block.is_empty(), part.is_beside) {
            (true, _) => "",
            (false, true) => " · ",
            (false, false) => "\n",
        };
        let after = members - shown - usize::from(part.is_member);
        let reached = length(&block) + length(between) + length(&part.text);
        if reached + length(&left_out(after)) > longest {
            break;
        }
        block.push_str(between);
        block.push_str(&part.text);
        shown += usize::from(part.is_member);
    }
    block.push_str(&left_out(members - shown));
    block
}
