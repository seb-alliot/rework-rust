//! `/admin/achievements`: the achievements of the rank card given by hand, as
//! `admin/Achievements.svelte`.
use std::collections::HashMap;

use runique::prelude::*;

use administration_frame::{
    console::Console,
    figures::{ZONE, discord_image},
    visit::Visit,
};
use guild_core::user::rank_card::catalogue::{ACHIEVEMENTS, Achievement, MANUAL};
use page_profile::rank_card::{Drawing, Tier, drawing, label_text, tiers};
use tools::writing::{
    kept_texts::kept_texts,
    local_dates::{LocalDate, Written},
    translated_texts::{Texts, number, text, text_with},
};

const TEMPLATE: &str = "pages/administration/achievements.html";
const PATH: &str = "/admin/achievements";
const API: &str = "/api/admin/achievements";
const LONGEST_NOTE: usize = 300;

const TEXTS: &[&str] = &[
    "aach_granted",
    "aach_revoked",
    "cns_ach_give",
    "cns_ach_nobody",
    "cns_ach_note",
    "cns_ach_note_ph",
    "cns_ach_one",
    "cns_ach_submit",
    "cns_ach_take",
    "cns_ach_take_yes",
    "cns_ach_user",
    "cns_ach_user_why",
];

/// Who holds each achievement, by its id, and the profile of everyone named.
#[derive(Default, Deserialize)]
struct Given {
    holders: HashMap<String, Vec<Holder>>,
    profiles: HashMap<String, Profile>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Holder {
    user_id: String,
    unlocked_at: DateTime<Utc>,
    granted_by: Option<String>,
    note: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    username: Option<String>,
    avatar_url: Option<String>,
}

/// What `pages/administration/achievements.html` shows.
#[derive(Serialize)]
struct AchievementsPage {
    /// Why there is no holder.
    failure: Option<String>,
    longest_note: usize,
    tiers: Vec<Tier>,
    awards: Vec<Award>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Award {
    id: &'static str,
    label: &'static str,
    description: &'static str,
    drawing: Drawing,
    count: String,
    holders: Vec<Line>,
}

#[derive(Serialize)]
struct Line {
    id: String,
    name: String,
    avatar: Option<String>,
    date: LocalDate,
    /// Who gave it, then their note.
    about: Vec<String>,
    /// Asked before it is taken back.
    question: String,
}

pub async fn achievements(visit: Visit) -> Response {
    let (mut given, failure) = match visit.ask_bot_or_say::<Given>(API).await {
        Ok(given) => (given, None),
        Err(why) => (Given::default(), Some(why)),
    };
    let console = Console::of(&visit.session, PATH).described(text("cns_ach_desc"));
    let page = AchievementsPage {
        failure,
        longest_note: LONGEST_NOTE,
        tiers: tiers(),
        awards: ACHIEVEMENTS
            .iter()
            .filter(|achievement| achievement.metric == MANUAL)
            .map(|achievement| {
                let holders = given.holders.remove(achievement.id).unwrap_or_default();
                Award::of(achievement, holders, &given.profiles)
            })
            .collect(),
        text: kept_texts(TEXTS),
    };
    visit.show(TEMPLATE, &console, "achievements", &page).await
}

impl Award {
    fn of(
        achievement: &Achievement,
        holders: Vec<Holder>,
        profiles: &HashMap<String, Profile>,
    ) -> Self {
        let label = label_text(&achievement.label);
        Self {
            id: achievement.id,
            label,
            description: label_text(&achievement.description),
            drawing: drawing(achievement),
            count: number(holders.len() as i64),
            holders: holders
                .into_iter()
                .map(|holder| Line::of(holder, label, profiles))
                .collect(),
        }
    }
}

impl Line {
    fn of(holder: Holder, label: &str, profiles: &HashMap<String, Profile>) -> Self {
        // Discord may not know them any more: their id names them.
        let name_of = |id: &str| {
            let profile = profiles.get(id);
            let known = profile.and_then(|profile| profile.username.clone());
            known.unwrap_or_else(|| id.to_string())
        };
        let name = name_of(&holder.user_id);
        let giver = holder.granted_by.as_deref();
        let giver = giver.map(|id| text_with("cns_ach_by", &[("name", &name_of(id))]));
        let note = holder.note.filter(|note| !note.is_empty());
        let profile = profiles.get(&holder.user_id);
        Self {
            question: text_with(
                "cns_ach_take_question",
                &[("label", label), ("name", &name)],
            ),
            name,
            avatar: profile.and_then(|profile| discord_image(profile.avatar_url.as_deref())),
            date: LocalDate::of(&holder.unlocked_at, Written::Day, &ZONE),
            about: [giver, note].into_iter().flatten().collect(),
            id: holder.user_id,
        }
    }
}
