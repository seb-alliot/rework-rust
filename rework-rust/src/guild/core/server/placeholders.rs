//! The words between braces a server's staff writes in its messages (`{user}`,
//! `{server}`…), as `placeholders.ts` replaces them in the bot, and the channels and
//! roles it names.
use std::borrow::Cow;

use base_discord::server_content::server::{Member, Server};

/// The first moment of Discord's identifiers, in milliseconds.
const DISCORD_EPOCH: u64 = 1_420_070_400_000;

/// `text` with what is known of the server, and of the `member` it is about. What
/// is counted elsewhere (bots, voice, activity) is 0, as in the bot when nobody
/// gives it.
pub fn filled(text: &str, server: &Server, member: Option<&Member>) -> String {
    let members = || server.member_count.unwrap_or(0).to_string();
    let channels = || server.channels.len().to_string();
    let boosts = || server.boost_count.unwrap_or(0).to_string();
    let mention = || member.map_or_else(String::new, |member| format!("<@{}>", member.id()));
    let account = || {
        member.map_or_else(String::new, |member| {
            without_mass_mention(&member.user.username)
        })
    };
    let shown = || {
        member.map_or_else(String::new, |member| {
            without_mass_mention(member.shown_name())
        })
    };

    let mut filled = Cow::Borrowed(text);
    let mut put = |names: &[&str], value: &dyn Fn() -> String| {
        for name in names {
            if filled.contains(name) {
                filled = Cow::Owned(filled.replace(name, &value()));
            }
        }
    };
    let nothing = || "0".to_string();
    put(&["{server}", "{serveur}"], &|| server.name.clone());
    put(&["{memberCount}", "{membres}", "{members}"], &members);
    // The bot takes away the bots it holds in memory: none is held here.
    put(&["{server.human_count}"], &members);
    put(&["{botCount}", "{bots}"], &nothing);
    put(&["{onlineCount}", "{online}", "{enLigne}"], &nothing);
    put(&["{voiceCount}", "{vocal}"], &nothing);
    put(&["{channelCount}", "{salons}"], &channels);
    put(&["{categoryCount}", "{categories}"], &nothing);
    put(&["{boostCount}", "{boosts}"], &boosts);
    put(&["{activityCount}", "{actifs}"], &nothing);
    put(
        &["{roleCount}", "{count}", "{goal}", "{objectif}"],
        &nothing,
    );
    put(&["{membreObjectif}"], &members);
    put(&["{user}", "{utilisateur}"], &mention);
    put(&["{username}", "{pseudo}"], &account);
    put(&["{user.created}"], &|| {
        member.map_or_else(String::new, |member| created_on(member.id()))
    });
    put(&["{displayName}", "{nom}"], &shown);
    filled.into_owned()
}

/// The day the account was made, which Discord writes in the reader's time zone.
fn created_on(user_id: &str) -> String {
    user_id.parse::<u64>().map_or_else(
        |_| String::new(),
        |id| format!("<t:{}:D>", ((id >> 22) + DISCORD_EPOCH) / 1000),
    )
}

/// `text`, which a member wrote, without the power to notify everyone: it reads the
/// same.
pub fn without_mass_mention(text: &str) -> String {
    text.replace("@everyone", "@\u{200b}everyone")
        .replace("@here", "@\u{200b}here")
}

/// `text` with the channels and the roles it names (`#general`, `@Staff`) written as
/// mentions, the longest name first. In an embed they notify nobody.
// Bot: mentions.ts, `resolveTextMentions`.
pub fn with_mentions(text: &str, server: &Server) -> String {
    let mut channels: Vec<(&str, &str)> = server
        .channels
        .iter()
        .map(|channel| (channel.name.as_str(), channel.id.as_str()))
        .collect();
    let mut roles: Vec<(&str, &str)> = server
        .roles
        .iter()
        .filter(|role| !server.is_everyone(role))
        .map(|role| (role.name.as_str(), role.id.as_str()))
        .collect();
    for named in [&mut channels, &mut roles] {
        named.retain(|(name, _)| !name.is_empty());
        named.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
    }

    let mut written = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['#', '@']) {
        let (before, marked) = rest.split_at(at);
        written.push_str(before);
        let (mark, after) = marked.split_at(1);
        let (named, sign) = match mark {
            "#" => (&channels, "#"),
            _ => (&roles, "@&"),
        };
        let found = named
            .iter()
            .find_map(|(name, id)| Some((id, without_name(after, name)?)));
        match found {
            Some((id, left)) => {
                written.push_str(&format!("<{sign}{id}>"));
                rest = left;
            }
            None => {
                written.push_str(mark);
                rest = after;
            }
        }
    }
    written.push_str(rest);
    written
}

/// What follows `name` at the start of `text`, whatever its case; `None` when the text
/// starts with another word.
fn without_name<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let mut left = text.chars();
    for letter in name.chars() {
        let read = left.next()?;
        if read != letter && !read.to_lowercase().eq(letter.to_lowercase()) {
            return None;
        }
    }
    let goes_on = |next: char| next.is_alphanumeric() || next == '_';
    let left = left.as_str();
    (!left.starts_with(goes_on)).then_some(left)
}
