//! Who is thanked the most, and what would help the module.
use runique::prelude::*;

use super::{
    Period, address,
    answer::{Answer, Entry},
};
use pages_core::dashboard::shared::{
    figures::measures::{Figure, PageTab},
    people::shown_members::{MemberFiles, ShownMember},
    writing::translated_texts::{number, text, text_with},
};

#[derive(Serialize)]
pub struct Overview {
    figures: Vec<Figure>,
    /// Where to give roles, when none is given.
    tiers: Option<String>,
    /// No one was thanked for a week.
    is_quiet: bool,
    periods: Vec<PageTab>,
    ranking: Vec<Ranked>,
    /// What to say when there is no one in it.
    none: String,
}

#[derive(Serialize)]
struct Ranked {
    rank: i64,
    member: ShownMember,
    points: String,
    /// Out of what the first one has.
    percent: i64,
    history: String,
    history_label: String,
    adjust_label: String,
}

pub fn load(answer: Answer, files: &MemberFiles, guild_id: &str, period: Period) -> Overview {
    let Answer {
        config,
        leaderboard,
        stats,
        ..
    } = answer;
    let most = leaderboard
        .entries
        .first()
        .map_or(1, |entry| entry.total_rep.max(1));
    Overview {
        figures: [
            ("rep_total_votes", stats.total_votes),
            ("rep_votes_last_7_days", stats.votes_this_week),
            ("rep_status_active_givers", stats.givers_this_week),
        ]
        .into_iter()
        .map(|(label, value)| Figure::new(label, number(value)))
        .collect(),
        tiers: config
            .tiers
            .is_empty()
            .then(|| address(guild_id, "/tiers", &[])),
        is_quiet: stats.total_votes > 0 && stats.votes_this_week == 0,
        periods: Period::links(period, |code| address(guild_id, "", &[("period", code)])),
        ranking: leaderboard
            .entries
            .into_iter()
            .map(|entry| ranked(entry, most, files, guild_id))
            .collect(),
        none: text(if period == Period::All {
            "rep_no_votes_desc"
        } else {
            "rep_no_votes_period_desc"
        }),
    }
}

fn ranked(entry: Entry, most: i64, files: &MemberFiles, guild_id: &str) -> Ranked {
    let Entry {
        user_id,
        total_rep,
        rank,
        display_name,
        avatar_url,
    } = entry;
    let member = files.show(&user_id, display_name.as_deref(), avatar_url.as_deref());
    let of_them = |label: &str| text_with(label, &[("name", &member.name)]);
    Ranked {
        rank,
        points: number(total_rep),
        percent: (total_rep * 100 / most).clamp(0, 100),
        history: address(guild_id, "/history", &[("member", &user_id)]),
        history_label: of_them("rep_show_member_history"),
        adjust_label: of_them("rep_adjust_member_aria"),
        member,
    }
}
