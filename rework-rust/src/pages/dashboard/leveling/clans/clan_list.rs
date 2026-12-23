//! The clans of the server, what they all share, and what the bot is doing to
//! their members.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{
    Asked, Places,
    answer::{Clan, Overview, Task},
    next_season, season_badge, version_of,
};
use crate::pages::dashboard::shared::{
    form_choices::{Choice, keeping},
    member_visit::Visit,
    translated_texts::{Texts, number, text, text_with, texts},
};
use crate::settings::SETTINGS;

/// What `rebalance.js` says as the plan is worked out.
const REBALANCE_TEXTS: &[&str] = &[
    "clan_rebalance_basis_current",
    "clan_rebalance_basis_none",
    "clan_rebalance_basis_previous",
    "clan_rebalance_computing",
    "clan_rebalance_confirm_desc",
    "clan_rebalance_err_no_target",
    "clan_rebalance_err_preview",
    "clan_rebalance_err_run",
    "clan_rebalance_excl_leader",
    "clan_rebalance_excl_manual",
    "clan_rebalance_excl_multi",
    "clan_rebalance_excl_open_bet",
    "clan_rebalance_excl_protected",
    "clan_rebalance_excl_split",
    "clan_rebalance_exclude_btn",
    "clan_rebalance_exclude_title",
    "clan_rebalance_include_title",
    "clan_rebalance_launch_btn",
    "clan_rebalance_launching",
    "clan_rebalance_linked_accounts",
    "clan_rebalance_moves_heading",
    "clan_rebalance_points",
    "clan_rebalance_preview_btn",
    "clan_rebalance_reference_current",
    "clan_rebalance_reference_previous",
    "clan_rebalance_reference_random",
    "clan_rebalance_size_auto",
    "clan_rebalance_target_tag",
];

#[derive(Serialize)]
pub struct ClanList {
    /// Of the settings its form holds.
    version: String,
    public_page: String,
    assigns_on_join: bool,
    sends_digest: bool,
    /// Said under the digest when some clans have no headquarters; empty otherwise.
    without_headquarters: String,
    feed_channel_id: String,
    feed_channels: Vec<Choice>,
    announcement_channel_id: String,
    announcement_channels: Vec<Choice>,
    boosts_giveaways: bool,
    rewards_leaders: bool,
    season: String,
    next_season: Asked,
    task: Option<TaskShown>,
    clears: Asked,
    distributes: Asked,
    rows: Vec<Row>,
    /// The fields of a new clan.
    blank: Fields,
    rebalance: Option<Rebalance>,
}

#[derive(Serialize)]
struct TaskShown {
    label: String,
    progress: String,
    percent: i64,
}

#[derive(Serialize)]
struct Row {
    id: String,
    name: String,
    description: String,
    role: String,
    /// None for a clan without headquarters.
    channel: Option<String>,
    leader_role: Option<String>,
    members: String,
    points: String,
    deletes: String,
    fields: Fields,
}

/// What the window of a clan picks from, with what the clan holds.
#[derive(Serialize)]
struct Fields {
    role_id: String,
    roles: Vec<Choice>,
    channel_id: String,
    channels: Vec<Choice>,
    leader_role_id: String,
    leader_roles: Vec<Choice>,
}

/// What `rebalance.js` works with.
#[derive(Serialize)]
struct Rebalance {
    clans: Vec<Value>,
    /// Those well under the average: the new ones, most often.
    targets: Vec<String>,
    word: String,
    /// `Saisis ÉQUILIBRER pour confirmer`.
    asks_word: String,
    texts: Texts,
}

pub fn load(visit: &Visit, overview: &Overview, places: Places, roles: Vec<Choice>) -> ClanList {
    let clans = &overview.clans;
    let Places { all, written } = places;
    let lacking: Vec<&str> = clans
        .iter()
        .filter(|clan| filled(&clan.general_channel_id).is_none())
        .map(|clan| clan.name.as_str())
        .collect();
    // A role of a clan is written without its `@`.
    let plain_roles: Vec<Choice> = roles
        .iter()
        .map(|role| Choice {
            id: role.id.clone(),
            name: role.name.trim_start_matches('@').to_string(),
        })
        .collect();
    let fields_of = |clan: Option<&Clan>| {
        let role_id = clan.map(|clan| clan.role_id.clone());
        let channel_id = clan.and_then(|clan| clan.general_channel_id.clone());
        let leader_role_id = clan.and_then(|clan| clan.leader_role_id.clone());
        Fields {
            roles: keeping(plain_roles.clone(), &[&role_id], ""),
            channels: keeping(all.clone(), &[&channel_id], "#"),
            leader_roles: keeping(roles.clone(), &[&leader_role_id], "@"),
            role_id: role_id.unwrap_or_default(),
            channel_id: channel_id.unwrap_or_default(),
            leader_role_id: leader_role_id.unwrap_or_default(),
        }
    };
    let named = |id: &str, known: &[Choice], sign: char| {
        known.iter().find(|choice| choice.id == id).map_or_else(
            || text_with("clan_id_fallback", &[("id", id)]),
            |choice| choice.name.trim_start_matches(sign).to_string(),
        )
    };
    let settings = json!({
        "clanAutoAssignOnJoin": overview.clan_auto_assign_on_join,
        "clanWeeklyDigest": overview.clan_weekly_digest,
        "clanPointsFeedChannelId": overview.clan_points_feed_channel_id,
        "clanAnnouncementChannelId": overview.clan_announcement_channel_id,
        "clanRewardGiveaway": overview.clan_reward_giveaway,
        "clanRewardLeaderRole": overview.clan_reward_leader_role,
    });
    ClanList {
        version: version_of(&settings),
        public_page: format!("{}/{}/clan-rpg", SETTINGS.dashboard_url, visit.guild_id()),
        assigns_on_join: overview.clan_auto_assign_on_join,
        sends_digest: overview.clan_weekly_digest,
        without_headquarters: if lacking.is_empty() {
            String::new()
        } else {
            text_with("clan_digest_missing_hq", &[("clans", &lacking.join(", "))])
        },
        feed_channel_id: overview
            .clan_points_feed_channel_id
            .clone()
            .unwrap_or_default(),
        feed_channels: keeping(written, &[&overview.clan_points_feed_channel_id], "#"),
        announcement_channel_id: overview
            .clan_announcement_channel_id
            .clone()
            .unwrap_or_default(),
        announcement_channels: keeping(all.clone(), &[&overview.clan_announcement_channel_id], "#"),
        boosts_giveaways: overview.clan_reward_giveaway,
        rewards_leaders: overview.clan_reward_leader_role,
        season: season_badge(overview),
        next_season: next_season(),
        task: overview.task_in_progress.as_ref().map(task_shown),
        clears: Asked::new(&text("clan_confirm_desc_clear"), "clan_confirm_word_clear"),
        distributes: Asked::new(
            &text("clan_confirm_desc_distribute"),
            "clan_confirm_word_distribute",
        ),
        rows: clans
            .iter()
            .map(|clan| Row {
                id: clan.id.clone(),
                name: clan.name.clone(),
                description: clan.description.clone().unwrap_or_default(),
                role: named(&clan.role_id, &roles, '@'),
                channel: filled(&clan.general_channel_id)
                    .map(|id| format!("#{}", named(id, &all, '#'))),
                leader_role: filled(&clan.leader_role_id).map(|id| named(id, &roles, '@')),
                members: number(clan.member_count),
                points: format!("{} XP", number(clan.total_xp)),
                deletes: text_with("clan_confirm_delete", &[("name", &clan.name)]),
                fields: fields_of(Some(clan)),
            })
            .collect(),
        blank: fields_of(None),
        rebalance: (clans.len() > 1).then(|| rebalance(clans)),
    }
}

/// `id` when it holds one.
fn filled(id: &Option<String>) -> Option<&str> {
    id.as_deref().filter(|id| !id.is_empty())
}

fn task_shown(task: &Task) -> TaskShown {
    let label = match task.kind.as_str() {
        "distribute" => "clan_task_type_distribute",
        "dedupe" => "clan_task_type_dedupe",
        "rebalance" => "clan_task_type_rebalance",
        _ => "clan_task_type_clear",
    };
    TaskShown {
        label: text(label),
        progress: format!("{} / {}", task.processed, task.total),
        percent: if task.total > 0 {
            (task.processed * 100 / task.total).clamp(0, 100)
        } else {
            0
        },
    }
}

fn rebalance(clans: &[Clan]) -> Rebalance {
    let members: i64 = clans.iter().map(|clan| clan.member_count).sum();
    let average = members as f64 / clans.len() as f64;
    let word = text("clan_rebalance_confirm_word");
    Rebalance {
        clans: clans
            .iter()
            .map(|clan| {
                json!({
                    "id": clan.id,
                    "name": clan.name,
                    "members": text_with(
                        "clan_rebalance_members_count",
                        &[("count", &clan.member_count.to_string())],
                    ),
                })
            })
            .collect(),
        targets: clans
            .iter()
            .filter(|clan| (clan.member_count as f64) < average / 2.0)
            .map(|clan| clan.id.clone())
            .collect(),
        asks_word: text_with("clan_type_to_confirm_label", &[("word", &word)]),
        word,
        texts: texts(REBALANCE_TEXTS),
    }
}
