//! A line for each movement of points, put together in as few messages as they
//! fit in.
use runique::prelude::*;
use runique::translation::Lang;

use super::{super::WHOLE_CLAN, Movement};
use base_writing::{
    discord_text::without_format,
    format::grouped_number,
    sent_values::{cut_text, length},
};

/// The longest text of a message.
pub(super) const LONGEST: usize = 2000;
const LONGEST_NAME: usize = 100;
/// The origins the catalogue names; another is shown as it is.
const NAMED: [&str; 20] = [
    "XP",
    "ADMIN",
    "BOOST",
    "DAILY_ALGO",
    "BET",
    "BET_TOP1",
    "BET_TOP2",
    "BET_TOP3",
    "DEBT",
    "DROP",
    "RPG",
    "RPG_BOSS",
    "RPG_MOB",
    "RPG_ITEM",
    "RPG_RAID",
    "RPG_QUEST",
    "RPG_FIRST_KILL",
    "RPG_FISHBOOK",
    "RPG_TOWER",
    "RPG_TOWER_CLAN",
];

pub(super) fn number(lang: &Lang, amount: i64) -> String {
    grouped_number(amount, lang.code())
}

/// `+1 200` or `-30`.
pub(super) fn signed(lang: &Lang, amount: i64) -> String {
    let sign = if amount < 0 { '-' } else { '+' };
    let size = i64::try_from(amount.unsigned_abs()).unwrap_or(i64::MAX);
    format!("{sign}{}", number(lang, size))
}

pub(super) fn origin(lang: &Lang, source: &str) -> String {
    if !NAMED.contains(&source) {
        return source.to_string();
    }
    let key = format!("bot.x3_clanfeed_src_{}", source.to_lowercase());
    lang.get(&key).to_string()
}

/// A mention of who holds the points, shown without notifying them.
pub(super) fn holder(lang: &Lang, user_id: &str) -> String {
    if user_id == WHOLE_CLAN {
        return lang.get("bot.x3_clanfeed_whole_clan").to_string();
    }
    format!("<@{user_id}>")
}

/// The name of a clan, its Discord format shown as written.
pub(super) fn clan_name(name: &str, longest: usize) -> String {
    if length(name) > longest {
        return without_format(&format!("{}…", cut_text(name, longest - 1)));
    }
    without_format(name)
}

pub(super) fn line(lang: &Lang, movement: &Movement, names: &HashMap<String, String>) -> String {
    let clan = names.get(&movement.clan_id).map_or_else(
        || lang.get("bot.x3_clanfeed_deleted_clan_lower").to_string(),
        |name| format!("**{}**", clan_name(name, LONGEST_NAME)),
    );
    let credit = if movement.credit > 0 {
        let part = lang.get("bot.x3_clanfeed_credit_part");
        format!(
            " {}",
            part.replace("{amount}", &number(lang, movement.credit))
        )
    } else {
        String::new()
    };
    // A stake wholly on credit moved nothing: only that part means something.
    let amount = if movement.amount == 0 && movement.credit > 0 {
        "±0".to_string()
    } else {
        signed(lang, movement.amount)
    };
    format!(
        "`{amount}`{credit} · {} · {clan} · {}",
        holder(lang, &movement.user_id),
        origin(lang, movement.source)
    )
}

/// The lines in messages Discord takes. A line is never split over two.
pub(super) fn in_messages(lines: Vec<String>) -> Vec<String> {
    let mut messages: Vec<String> = Vec::new();
    for line in lines {
        let line = if length(&line) > LONGEST {
            format!("{}…", cut_text(&line, LONGEST - 1))
        } else {
            line
        };
        match messages.last_mut() {
            Some(last) if length(last) + 1 + length(&line) <= LONGEST => {
                if !last.is_empty() {
                    last.push('\n');
                }
                last.push_str(&line);
            }
            _ => messages.push(line),
        }
    }
    messages.retain(|message| !message.is_empty());
    messages
}
