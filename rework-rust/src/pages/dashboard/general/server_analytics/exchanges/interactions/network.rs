//! What the graph says once read: groups, bridges, pairs, members alone.
use runique::prelude::*;

use super::bot_answers::{Named, NetworkAnswer, Totals};
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use server_analytics_frame::drawing::chart_card::written_number;
use tools::{
    figures::tiles::KpiTile,
    writing::translated_texts::{percent, text, text_with},
};

#[derive(Serialize)]
pub(super) struct Network {
    /// No link measured yet.
    is_empty: bool,
    tiles: Vec<KpiTile>,
    groups: Vec<Group>,
    bridges: Vec<Line>,
    pairs: Vec<Pair>,
    isolated: Vec<Line>,
}

#[derive(Serialize)]
struct Group {
    title: String,
    leaders: Vec<ShownMember>,
}

#[derive(Serialize)]
struct Line {
    member: ShownMember,
    meta: String,
}

#[derive(Serialize)]
struct Pair {
    a: ShownMember,
    b: ShownMember,
    reciprocal: bool,
    direction: String,
    counts: String,
}

pub(super) fn status(status: Option<&str>) -> &'static str {
    match status {
        Some("online") => "online",
        Some("idle") => "idle",
        Some("dnd") => "dnd",
        _ => "offline",
    }
}

pub(super) fn status_label(status: &str) -> String {
    match status {
        "online" => text("mcm_presence_online"),
        "idle" => text("d6_gig_status_idle"),
        "dnd" => text("mcm_presence_dnd"),
        _ => text("mcm_presence_offline"),
    }
}

pub(super) fn read(answer: &NetworkAnswer, members: &MemberFiles<'_>) -> Network {
    let totals = &answer.totals;
    let fallback = text("an_member_fallback");
    let show = |member: &Named| {
        members.show(
            &member.user_id,
            Some(
                member
                    .name
                    .as_deref()
                    .filter(|name| !name.is_empty())
                    .unwrap_or(&fallback),
            ),
            member.avatar_url.as_deref(),
        )
    };
    Network {
        is_empty: totals.links == 0.0,
        tiles: tiles(totals),
        groups: answer
            .groups
            .iter()
            .enumerate()
            .map(|(index, group)| Group {
                title: format!(
                    "{} · {}",
                    text_with("anx_net_group_n", &[("n", &(index + 1).to_string())]),
                    text_with(
                        "anx_net_group_size",
                        &[("count", &written_number(group.size))]
                    ),
                ),
                leaders: group.leaders.iter().map(show).collect(),
            })
            .collect(),
        bridges: answer
            .bridges
            .iter()
            .map(|bridge| Line {
                member: show(&bridge.member),
                meta: text_with(
                    "anx_net_bridge_groups",
                    &[("count", &written_number(bridge.groups))],
                ),
            })
            .collect(),
        pairs: answer
            .pairs
            .iter()
            .map(|pair| Pair {
                a: show(&pair.a),
                b: show(&pair.b),
                reciprocal: pair.reciprocal,
                direction: text(if pair.reciprocal {
                    "anx_net_mutual"
                } else {
                    "anx_net_one_way"
                }),
                counts: text_with(
                    "anx_net_pair_counts",
                    &[
                        ("replies", &written_number(pair.replies)),
                        ("mentions", &written_number(pair.mentions)),
                    ],
                ),
            })
            .collect(),
        isolated: answer
            .isolated
            .iter()
            .map(|member| Line {
                member: show(&member.member),
                meta: text_with(
                    "anx_net_messages",
                    &[("count", &written_number(member.messages))],
                ),
            })
            .collect(),
    }
}

fn tiles(totals: &Totals) -> Vec<KpiTile> {
    let tile = |label: &str, value: String, hint: Option<&str>| KpiTile {
        label: text(label),
        value,
        hint: hint.map(text).unwrap_or_default(),
    };
    vec![
        tile(
            "anx_net_members",
            written_number(totals.members),
            Some("anx_net_members_hint"),
        ),
        tile("anx_net_links", written_number(totals.links), None),
        tile(
            "anx_net_reciprocity",
            totals
                .reciprocity
                .map_or_else(|| "–".to_string(), |share| percent(share, 1)),
            Some("anx_net_reciprocity_hint"),
        ),
        tile(
            "anx_net_isolated",
            written_number(totals.isolated_count),
            Some("anx_net_isolated_hint"),
        ),
    ]
}
