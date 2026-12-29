//! The blocks of a page that show or do something of the server: its rankings, its news,
//! the opening of a ticket. Their settings are brought back to what each knows.
// Shared: packages/shared/src/site/modules.ts, `normalizeModuleConfig`.
use std::ops::RangeInclusive;

use reqwest::Url;
use runique::prelude::{
    HashSet,
    serde_json::{Value, json},
};

use crate::document::sent::{one_of, whole};
use base_writing::{
    format::{is_discord_id, is_row_id, strings_in},
    sent_values::{cut_text, text},
};

const LAYOUTS: [&str; 2] = ["cards", "list"];
const FIGURES: [&str; 10] = [
    "members",
    "online",
    "boosts",
    "channels",
    "messages30d",
    "voiceHours30d",
    "joined30d",
    "wikiPages",
    "blogArticles",
    "custom",
];
const MEMBER_PARTS: [&str; 6] = [
    "home",
    "tickets",
    "applications",
    "progress",
    "events",
    "settings",
];
const MOST_PARTNERS: usize = 48;
const MOST_FIGURES: usize = 6;
const MOST_NAMED: usize = 20;
const LONGEST_ADDRESS: usize = 500;

/// The settings of the block `key`, from those `sent`; `None` for a block that doesn't
/// exist.
pub(crate) fn settings_of(key: &str, sent: &Value) -> Option<Value> {
    let among = |name: &str, allowed: &[&'static str], usual| one_of(&sent[name], allowed, usual);
    let limit = |limits: RangeInclusive<i32>, usual| whole(&sent["limit"], limits, usual);
    let words = |name: &str, longest| cut_text(text(sent.get(name)), longest);
    Some(match key {
        "memberApp" => json!({
            "app": among("app", &MEMBER_PARTS, "home"),
            "id": row_id(&sent["id"]),
        }),
        "staff" => json!({
            "layout": among("layout", &["grid", "org"], "grid"),
            "hierarchyIds": row_ids(&sent["hierarchyIds"]),
        }),
        "news" | "events" => json!({
            "limit": limit(1..=24, 6),
            "layout": among("layout", &LAYOUTS, "cards"),
        }),
        "partners" => json!({ "items": partners(&sent["items"]) }),
        "keyStats" => json!({ "items": figures(&sent["items"]) }),
        "recruitment" => json!({ "formIds": row_ids(&sent["formIds"]) }),
        "form" => json!({ "formId": row_id(&sent["formId"]) }),
        "suggestions" => json!({
            "limit": limit(1..=50, 10),
            "filter": among("filter", &["open", "accepted", "all"], "open"),
            "allowSubmit": sent["allowSubmit"] != false,
        }),
        "leaderboard" => json!({
            "variant": among(
                "variant",
                &["xp", "prestige", "reputation", "season", "economy"],
                "xp",
            ),
            "limit": limit(3..=100, 10),
        }),
        "clans" => json!({
            "variant": among("variant", &["leveling", "rpg"], "leveling"),
            "limit": limit(3..=50, 10),
        }),
        "giveaways" => json!({
            "filter": among("filter", &["active", "ended", "all"], "active"),
            "limit": limit(1..=24, 6),
        }),
        "seasons" | "voteLeaderboard" => json!({ "limit": limit(3..=50, 10) }),
        "marketplace" => json!({ "limit": limit(1..=48, 12) }),
        "starboard" => json!({ "limit": limit(1..=24, 6) }),
        "birthdays" => json!({ "limit": limit(1..=24, 8) }),
        "tournament" => json!({ "tournamentId": row_id(&sent["tournamentId"]) }),
        "changelog" => json!({
            "days": whole(&sent["days"], 7..=90, 30),
            "limit": limit(3..=50, 15),
        }),
        "wikiIndex" => json!({ "parentId": row_id(&sent["parentId"]) }),
        "blogList" => json!({
            "limit": limit(1..=24, 6),
            "tag": words("tag", 40),
            "layout": among("layout", &LAYOUTS, "cards"),
        }),
        "join" => json!({ "label": words("label", 60) }),
        "channelFeed" => {
            let channel = sent["channelId"].as_str().filter(|id| is_discord_id(id));
            json!({ "channelId": channel.unwrap_or_default(), "limit": limit(1..=20, 5) })
        }
        "rules" | "serverStats" | "appeal" | "ticket" | "vote" | "profile" | "memberSettings"
        | "memberRewards" | "memberInventory" | "memberQuests" | "memberApplications"
        | "search" | "pulse" | "members" | "voice" => json!({}),
        _ => return None,
    })
}

fn is_id(id: &str) -> bool {
    is_row_id(&id.to_ascii_lowercase())
}

/// The identifier of a row, empty for anything else.
fn row_id(sent: &Value) -> &str {
    sent.as_str().filter(|id| is_id(id)).unwrap_or_default()
}

fn row_ids(sent: &Value) -> Vec<&str> {
    let mut known = HashSet::new();
    strings_in(sent)
        .filter(|id| is_id(id) && known.insert(*id))
        .take(MOST_NAMED)
        .collect()
}

fn partners(sent: &Value) -> Vec<Value> {
    let sent = sent.as_array().into_iter().flatten();
    sent.filter(|partner| partner.is_object())
        .take(MOST_PARTNERS)
        .filter_map(|partner| {
            let words = |name: &str, longest| cut_text(text(partner.get(name)), longest);
            let name = words("name", 80);
            let logo = web_address(words("logoUrl", LONGEST_ADDRESS));
            (!name.is_empty()).then(|| {
                json!({
                    "name": name,
                    "description": words("description", 400),
                    "logoUrl": if logo.starts_with("https:") { logo } else { String::new() },
                    "url": web_address(words("url", LONGEST_ADDRESS)),
                })
            })
        })
        .collect()
}

fn figures(sent: &Value) -> Vec<Value> {
    let sent = sent.as_array().into_iter().flatten();
    sent.filter(|figure| figure.is_object())
        .take(MOST_FIGURES)
        .filter_map(|figure| {
            let words = |name: &str, longest| cut_text(text(figure.get(name)), longest);
            let (label, value) = (words("label", 40), words("value", 20));
            let metric = one_of(&figure["metric"], &FIGURES, "members");
            // One the owner writes needs its name and its value.
            let is_whole = metric != "custom" || !label.is_empty() && !value.is_empty();
            is_whole.then(|| json!({ "metric": metric, "label": label, "value": value }))
        })
        .collect()
}

/// `http` or `https`, empty for anything else.
fn web_address(sent: &str) -> String {
    let address = Url::parse(sent).ok();
    let address = address.filter(|address| matches!(address.scheme(), "http" | "https"));
    address
        .map(|address| address.to_string())
        .unwrap_or_default()
}
