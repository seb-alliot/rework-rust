//! What the other servers decided about the member, in their case.
// Bot: memberCaseService.ts, `buildCrossServerFieldValue`.
use runique::chrono::TimeDelta;

use guild_members::member_file::case::elsewhere::Sanctions;
use guild_moderation::applied_sanctions::duration;

use super::{kinds, read::Case};
use crate::ink::{Ink, relative};
use base_writing::sent_values::shortened;

const SHOWN: usize = 5;
const LONGEST: usize = 1000;
const LONGEST_REASON: usize = 90;
const LONGEST_NAME: usize = 30;

/// `None` when the server doesn't share its sanctions, or the others gave none.
fn given(case: &Case) -> Option<&Sanctions> {
    let elsewhere = case.elsewhere.as_ref()?;
    (elsewhere.enabled && elsewhere.total > 0).then_some(elsewhere)
}

fn servers(ink: &Ink, count: usize) -> String {
    let text = if count > 1 {
        "y4_memberCase_cross_servers_many"
    } else {
        "y4_memberCase_cross_servers_one"
    };
    ink.say(text, &[("count", &count.to_string())])
}

/// How many, on how many servers; empty when there is nothing to tell.
pub fn line(case: &Case) -> String {
    let Some(elsewhere) = given(case) else {
        return String::new();
    };
    let ink = &case.ink;
    let text = if elsewhere.total > 1 {
        "y4_memberCase_cross_sanctions_many"
    } else {
        "y4_memberCase_cross_sanctions_one"
    };
    let sanctions = ink.say(text, &[("count", &elsewhere.total.to_string())]);
    let servers = servers(ink, elsewhere.server_count);
    let values = [("sanctions", sanctions.as_str()), ("servers", &servers)];
    ink.say("y4_memberCase_cross_line", &values)
}

/// The latest ones, then how many of each kind.
pub fn block(case: &Case) -> Option<String> {
    let elsewhere = given(case)?;
    let ink = &case.ink;
    let mut lines: Vec<String> = Vec::with_capacity(SHOWN + 2);
    for recent in elsewhere.recent.iter().take(SHOWN) {
        let state = if recent.status == "ACTIVE" {
            "🔴"
        } else {
            "⚪"
        };
        let lasts = lasting(ink, recent.duration_seconds);
        let server = shortened(&recent.guild_name, LONGEST_NAME);
        let when = relative(recent.created_at.0);
        let label = kinds::label(recent.kind);
        let reason = match recent.reason.trim() {
            "" => String::new(),
            reason => format!("\n┗ *{}*", shortened(reason, LONGEST_REASON)),
        };
        lines.push(format!(
            "{state} **{label}**{lasts} · {server} · {when}{reason}"
        ));
    }
    let shown = i64::try_from(SHOWN).unwrap_or(i64::MAX);
    if elsewhere.total > shown {
        let more = (elsewhere.total - shown).to_string();
        lines.push(ink.say("y4_memberCase_cross_more", &[("count", &more)]));
    }
    let counts = kinds::counted(|kind| elsewhere.breakdown.get(kind).copied().unwrap_or(0));
    if !counts.is_empty() {
        lines.push(format!("`{counts}`"));
    }
    let list = shortened(&lines.join("\n"), LONGEST);
    let servers = servers(ink, elsewhere.server_count);
    let total = elsewhere.total.to_string();
    let values = [
        ("total", total.as_str()),
        ("servers", &servers),
        ("list", &list),
    ];
    Some(ink.say("y4_memberCase_cross_header", &values))
}

/// ` · 2 hours`, or nothing for what has no duration.
pub fn lasting(ink: &Ink, seconds: Option<i32>) -> String {
    let seconds = seconds.filter(|seconds| *seconds != 0);
    seconds.map_or_else(String::new, |seconds| {
        let lasts = TimeDelta::seconds(i64::from(seconds));
        format!(" · {}", duration::in_full(lasts, ink.lang))
    })
}
