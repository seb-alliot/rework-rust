//! The texts a server writes for its draws, with what they name between braces.
use crate::draws::{
    display::look::{Look, Thresholds},
    mentions,
};
use base_writing::sent_values::cut_text;
use entities_community_life::giveaway::Model;

/// What Discord takes.
const LONGEST_MESSAGE: usize = 2000;

/// What the texts of the server name between braces, besides the draw itself.
#[derive(Default)]
pub(in crate::draws) struct Named<'a> {
    pub winners: &'a str,
    pub server: &'a str,
    pub description: &'a str,
    pub rewards: &'a str,
    pub roles: &'a str,
    pub thresholds: Thresholds,
}

pub(in crate::draws) fn entrants(draw: &Model) -> usize {
    draw.participants.as_ref().map_or(0, Vec::len)
}

/// `template` of the server, with what it names.
pub(in crate::draws) fn filled(template: &str, draw: &Model, named: &Named) -> String {
    let count = draw.winner_count.to_string();
    let entrants = entrants(draw).to_string();
    let host = draw.created_by_id.as_deref();
    let host = host.map_or_else(String::new, |host| format!("<@{host}>"));
    let ends = draw.ends_at.and_utc().timestamp();
    let (ends_at, ends_in) = (format!("<t:{ends}:f>"), format!("<t:{ends}:R>"));
    let least = [
        named.thresholds.account_days,
        named.thresholds.member_days,
        named.thresholds.level,
    ];
    let [account_days, member_days, level] = least.map(|least| least.to_string());
    let values = [
        ("{id}", draw.id.as_str()),
        ("{prize}", &draw.prize),
        ("{lot}", &draw.prize),
        ("{winnerCount}", &count),
        ("{gagnants}", &count),
        ("{participants}", &entrants),
        ("{winners}", named.winners),
        ("{description}", named.description),
        ("{bonus}", named.rewards),
        ("{bonusRoles}", named.roles),
        ("{host}", &host),
        ("{organisateur}", &host),
        ("{server}", named.server),
        ("{serveur}", named.server),
        ("{endsAt}", &ends_at),
        ("{endsRelative}", &ends_in),
        ("{minAccountAgeDays}", &account_days),
        ("{minMemberAgeDays}", &member_days),
        ("{minLevel}", &level),
    ];
    values
        .iter()
        .fold(template.to_string(), |text, (name, value)| {
            if text.contains(name) {
                text.replace(name, value)
            } else {
                text
            }
        })
}

/// What the server says of the result; `None` when it says nothing.
pub(in crate::draws) fn result(
    draw: &Model,
    look: &Look,
    winners: &[String],
    server: &str,
) -> Option<String> {
    let (template, named_winners) = if winners.is_empty() {
        let nobody = look.lang.get("bot.gvw_no_entrant").into_owned();
        ("announceNoWinnerTemplate", nobody)
    } else {
        ("announceWinnersTemplate", mentions(winners))
    };
    let named = Named {
        winners: &named_winners,
        server,
        ..Named::default()
    };
    let text = filled(look.text(template), draw, &named);
    (!text.trim().is_empty()).then(|| in_message(&text, look))
}

/// What the server says to a member of their click, by the setting of the text.
pub(in crate::draws) fn reply(draw: &Model, look: &Look, key: &str, server: &str) -> String {
    let named = Named {
        server,
        thresholds: look.thresholds,
        ..Named::default()
    };
    in_message(&filled(look.text(key), draw, &named), look)
}

/// `text` as a message takes it, with the emojis of the bot.
pub(in crate::draws) fn in_message(text: &str, look: &Look) -> String {
    cut_text(&look.emojis.draw(text), LONGEST_MESSAGE).to_string()
}
