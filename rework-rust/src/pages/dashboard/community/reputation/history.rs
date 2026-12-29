//! Every thanks, and the points the staff gave or took.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Asked, Period, address,
    answer::{Answer, Page, Vote},
};
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use dashboard_frame::{
    people::shown_members::{MemberFiles, ShownMember},
    visit::member_visit::Visit,
};
use guild_reputation::votes;
use tools::{
    answers::route_answers::{query_in, read_answer},
    figures::measures::PageTab,
    page::page_links::query_of,
    writing::translated_texts::{date_and_time, signed, text, text_with},
};

const ADJUSTMENT: &str = "ADJUSTMENT";

#[derive(Serialize)]
pub struct History {
    address: String,
    periods: Vec<PageTab>,
    member: Option<OneMember>,
    /// `None` when it can't be read.
    votes: Option<Vec<Shown>>,
    more: Option<String>,
}

/// Whose thanks are shown.
#[derive(Serialize)]
struct OneMember {
    label: String,
    everyone: String,
}

#[derive(Serialize)]
struct Shown {
    id: String,
    /// The points of an adjustment, and whether they were taken.
    adjustment: Option<String>,
    takes: bool,
    giver: ShownMember,
    receiver: ShownMember,
    reason: Option<String>,
    date: String,
    message: Option<String>,
    removal: String,
    /// The question to answer before it is removed.
    confirms: String,
    confirm_label: String,
}

pub async fn load(
    visit: &Visit,
    answer: &Answer,
    files: &MemberFiles<'_>,
    zone: &Tz,
    asked: &Asked,
) -> History {
    let period = Period::named(asked.period.as_deref());
    let id = visit.guild_id();
    let member = asked
        .member
        .as_deref()
        .filter(|id| is_discord_id(id))
        .unwrap_or_default();
    let query = query_of(&[
        ("period", period.code()),
        ("userId", member),
        ("cursor", asked.cursor.as_deref().unwrap_or_default()),
    ]);
    let page = read_answer::<Page>(async {
        let query = query_in(&format!("/reputation/votes{query}"))?;
        Ok::<_, Failure>(votes::read(visit.engine(), visit.member.clone(), query).await)
    })
    .await;
    let to = |period: &str, member: &str, cursor: &str| {
        let filters = [("period", period), ("member", member), ("cursor", cursor)];
        address(id, "/history", &filters)
    };
    History {
        address: to("", "", ""),
        periods: Period::links(period, |code| to(code, member, "")),
        member: (!member.is_empty()).then(|| {
            let votes = page.as_ref().map_or(&[][..], |page| &page.votes);
            OneMember {
                label: text_with(
                    "rep_history_member_filter",
                    &[("name", name_of(member, answer, votes))],
                ),
                everyone: to(period.in_address(), "", ""),
            }
        }),
        more: page
            .as_ref()
            .and_then(|page| page.next_cursor.as_deref())
            .map(|cursor| to(period.in_address(), member, cursor)),
        votes: page.map(|page| {
            let votes = page.votes.into_iter();
            votes.map(|vote| shown_vote(vote, files, zone)).collect()
        }),
    }
}

/// The address only holds their id.
fn name_of<'a>(member: &'a str, answer: &'a Answer, votes: &'a [Vote]) -> &'a str {
    let ranked = answer.leaderboard.entries.iter();
    let in_ranking = ranked
        .filter(|entry| entry.user_id == member)
        .find_map(|entry| entry.display_name.as_deref());
    let in_votes = || {
        votes.iter().find_map(|vote| {
            if vote.giver_id == member {
                vote.giver_name.as_deref()
            } else {
                let name = vote.receiver_name.as_deref();
                name.filter(|_| vote.receiver_id == member)
            }
        })
    };
    in_ranking.or_else(in_votes).unwrap_or(member)
}

fn shown_vote(vote: Vote, files: &MemberFiles, zone: &Tz) -> Shown {
    let giver = files.show(
        &vote.giver_id,
        vote.giver_name.as_deref(),
        vote.giver_avatar_url.as_deref(),
    );
    let receiver = files.show(
        &vote.receiver_id,
        vote.receiver_name.as_deref(),
        vote.receiver_avatar_url.as_deref(),
    );
    let points = vote.value.unwrap_or_default();
    let is_adjustment = vote.kind == ADJUSTMENT;
    let removal = text(if is_adjustment {
        "rep_delete_adjustment_title"
    } else {
        "rep_delete_vote_title"
    });
    Shown {
        adjustment: is_adjustment
            .then(|| text_with("rep_history_adjustment", &[("points", &signed(points))])),
        takes: points < 0,
        confirm_label: text("rep_delete_vote_confirm"),
        confirms: if is_adjustment {
            format!(
                "{removal}\n\n{}",
                text_with(
                    "rep_delete_adjustment_desc",
                    &[
                        ("points", &points.to_string()),
                        ("receiver", &receiver.name),
                    ],
                ),
            )
        } else {
            format!(
                "{removal}\n\n{}\n\n• {}",
                text_with(
                    "rep_delete_vote_desc",
                    &[("giver", &giver.name), ("receiver", &receiver.name)],
                ),
                text("rep_delete_vote_impact_gains"),
            )
        },
        removal,
        date: date_and_time(&vote.created_at, zone),
        id: vote.id,
        giver,
        receiver,
        reason: vote.reason.filter(|reason| !reason.is_empty()),
        message: vote.message_url,
    }
}
