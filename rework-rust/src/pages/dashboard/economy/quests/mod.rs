//! `/dashboard/{guild_id}/quests`: what members do to earn rewards. The quest
//! being written is in the address (`?edit={id}`, `?new=blank` or a template's
//! key); `?new` alone shows the templates.
mod form;
pub(in crate::pages) mod objectives;
pub mod writes;

use runique::prelude::serde_json::{self, Value};
use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use self::{
    form::Form,
    objectives::{TEMPLATES, name_of},
};
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices,
        htmx_forms::is_from_htmx,
        member_visit::{Visit, render_page},
        page_links::link_to,
        translated_texts::{Texts, number, text, text_with, texts},
    },
};
use crate::{
    common::response::Failure,
    guild::{
        access::InGuild,
        quests::{QuestRights, shown_to},
    },
};

const TEMPLATE: &str = "pages/dashboard/economy/quests.html";
/// What the buttons and the form change, for htmx.
const PART: &str = "pages/dashboard/economy/_quests_content.html";
const PATH: &str = "/quests";
const MODULE: &str = "quests";

const HOURS_PER_DAY: i64 = 24;
const HOURS_PER_WEEK: i64 = 7 * HOURS_PER_DAY;

const TEXTS: &[&str] = &[
    "mp_module_off_title",
    "nav_modules",
    "que_btn_cancel",
    "que_btn_delete",
    "que_btn_disable",
    "que_btn_enable",
    "que_btn_new",
    "que_choose_template",
    "que_custom_desc",
    "que_custom_title",
    "que_empty_cta",
    "que_empty_desc",
    "que_empty_title",
    "que_field_desc",
    "que_field_name",
    "que_field_reward_coins",
    "que_field_target",
    "que_field_type",
    "que_load_error",
    "que_page_desc",
    "que_page_title",
    "que_placeholder_desc",
    "que_placeholder_name",
    "que_stat_active",
    "que_stat_claimed",
    "que_stat_configured",
    "que_template_subtitle",
    "quz_cond_active_from",
    "quz_cond_active_until",
    "quz_cond_attachment",
    "quz_cond_categories",
    "quz_cond_channels",
    "quz_cond_exclude_channels",
    "quz_cond_exclude_roles",
    "quz_cond_hint",
    "quz_cond_hour_from",
    "quz_cond_hour_to",
    "quz_cond_hours_hint",
    "quz_cond_keywords",
    "quz_cond_keywords_hint",
    "quz_cond_link",
    "quz_cond_mention",
    "quz_cond_min_length",
    "quz_cond_prereq",
    "quz_cond_roles",
    "quz_cond_title",
    "quz_cond_weekdays",
    "quz_edit",
    "quz_repeatable",
    "quz_repeatable_hint",
    "quz_rew_add",
    "quz_rew_channel",
    "quz_rew_duration",
    "quz_rew_giveaway_pick",
    "quz_rew_item_pick",
    "quz_rew_level_xp",
    "quz_rew_message",
    "quz_rew_message_hint",
    "quz_rew_qty",
    "quz_rew_remove",
    "quz_rew_role_pick",
    "quz_rew_rpg_xp",
    "quz_rew_title",
    "quz_window",
    "quz_window_hours",
];

#[derive(Default, Deserialize)]
pub struct Asked {
    new: Option<String>,
    edit: Option<String>,
}

/// What `guild::quests` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    definitions: Vec<Quest>,
    total_claimed: i64,
    #[serde(default)]
    giveaways: Vec<Giveaway>,
    #[serde(default)]
    items: Vec<Item>,
}

#[derive(Deserialize)]
struct Giveaway {
    id: String,
    prize: String,
}

#[derive(Deserialize)]
struct Item {
    id: String,
    name: String,
    emoji: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Quest {
    id: String,
    name: String,
    description: String,
    emoji: String,
    objective: String,
    target: i64,
    window_hours: i64,
    repeatable: bool,
    reward_coins: i64,
    reward_xp: i64,
    conditions: Option<Conditions>,
    rewards: Option<Vec<Value>>,
    active_from: Option<DateTime<Utc>>,
    active_until: Option<DateTime<Utc>>,
    prerequisite_quest_id: Option<String>,
    enabled: bool,
    #[serde(default)]
    participants: i64,
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Conditions {
    channel_ids: Vec<String>,
    exclude_channel_ids: Vec<String>,
    category_ids: Vec<String>,
    role_ids: Vec<String>,
    exclude_role_ids: Vec<String>,
    min_length: Option<i64>,
    keywords: Vec<String>,
    require_attachment: bool,
    require_link: bool,
    require_mention: bool,
    weekdays: Vec<u8>,
    hour_from: Option<u8>,
    hour_to: Option<u8>,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(
    tag = "type",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields(deserialize = "camelCase")
)]
enum Reward {
    LevelXp {
        amount: i64,
    },
    Role {
        role_id: String,
        duration_hours: Option<i64>,
    },
    Item {
        item_id: String,
        quantity: Option<i64>,
    },
    GiveawayEntry {
        giveaway_id: String,
    },
    Message {
        #[serde(default)]
        content: String,
        channel_id: Option<String>,
    },
}

impl Reward {
    /// Its text; `None` for the experience, shown with its amount.
    fn name(&self) -> Option<&'static str> {
        match self {
            Self::LevelXp { .. } => None,
            Self::Role { .. } => Some("quz_rew_type_role"),
            Self::Item { .. } => Some("quz_rew_type_item"),
            Self::GiveawayEntry { .. } => Some("quz_rew_type_giveaway"),
            Self::Message { .. } => Some("quz_rew_type_message"),
        }
    }
}

/// What `pages/dashboard/economy/quests.html` shows.
#[derive(Serialize)]
struct QuestsPage {
    is_off: bool,
    modules: String,
    may_write: bool,
    may_delete: bool,
    /// Of the page, under which its forms are sent.
    address: String,
    /// `None` when they are closed to the member.
    list: Option<List>,
    /// Shown to pick from, before the form.
    templates: Vec<Starter>,
    form: Option<Form>,
    text: Texts,
}

#[derive(Serialize)]
struct List {
    configured: String,
    active: String,
    claimed: String,
    quests: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    id: String,
    name: String,
    description: String,
    is_on: bool,
    window: String,
    objective: String,
    /// The quest to finish before.
    locked_by: Option<String>,
    target: String,
    rewards: String,
    participants: String,
}

#[derive(Serialize)]
struct Starter {
    href: String,
    icon: &'static str,
    name: String,
    description: String,
    details: String,
}

pub async fn quests(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, asked).await
}

/// What `asked` opens: the whole page, or its part for htmx.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: Asked,
) -> Result<Response, Failure> {
    let (shell, answer) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        read(engine, &visit.member),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let (answer, rights) = answer?.unzip();
    let id = visit.guild_id();
    let address = link_to(id, PATH);
    let may_write = rights.as_ref().is_some_and(QuestRights::may_write);
    let form = match &answer {
        Some(answer) if may_write => form_of(engine, visit, answer, &asked).await?,
        _ => None,
    };
    let shows_templates = may_write && form.is_none() && asked.new.is_some();
    let page = QuestsPage {
        is_off: state.is_off(MODULE),
        modules: link_to(id, "/modules"),
        may_write,
        may_delete: rights.as_ref().is_some_and(QuestRights::may_delete),
        list: answer.as_ref().map(Answer::list),
        templates: if shows_templates {
            starters(&address)
        } else {
            Vec::new()
        },
        address,
        form,
        text: texts(TEXTS),
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "quests", &page))
}

/// The form `asked` opens, for a member who may write quests.
async fn read_form(
    engine: &AEngine,
    visit: &Visit,
    asked: &Asked,
) -> Result<Option<Form>, Failure> {
    match read(engine, &visit.member).await? {
        Some((answer, rights)) if rights.may_write() => {
            form_of(engine, visit, &answer, asked).await
        }
        _ => Ok(None),
    }
}

/// `None` when `asked` opens none.
async fn form_of(
    engine: &AEngine,
    visit: &Visit,
    answer: &Answer,
    asked: &Asked,
) -> Result<Option<Form>, Failure> {
    let edited = asked.edit.as_deref();
    let edited = edited.and_then(|id| answer.definitions.iter().find(|quest| quest.id == id));
    let template = asked.new.as_deref();
    let template = template.and_then(|key| TEMPLATES.iter().find(|start| start.key == key));
    let is_blank = asked.new.as_deref() == Some("blank");
    if edited.is_none() && template.is_none() && !is_blank {
        return Ok(None);
    }
    let (places, roles, zone) = tokio::join!(
        form_choices::places(visit),
        form_choices::roles(visit),
        visit.timezone(engine),
    );
    let known = form::Known {
        answer,
        places: places.unwrap_or_default(),
        roles: roles.unwrap_or_default(),
        address: &link_to(visit.guild_id(), PATH),
        zone: zone?,
    };
    Ok(Some(known.form(edited, template)))
}

/// The quests, with what the member may do; `None` when they are closed to them.
async fn read(
    engine: &AEngine,
    member: &InGuild,
) -> Result<Option<(Answer, QuestRights)>, Failure> {
    let (answer, rights) = match shown_to(&engine.db, member).await {
        Err(Failure::Refused(..)) => return Ok(None),
        shown => shown?,
    };
    Ok(Some((serde_json::from_value(answer)?, rights)))
}

fn starters(address: &str) -> Vec<Starter> {
    TEMPLATES
        .iter()
        .map(|start| Starter {
            href: format!("{address}?new={}", start.key),
            icon: start.icon,
            name: text(start.name),
            description: text(start.description),
            details: format!(
                "{} · {}",
                window_name(start.hours),
                name_of(start.objective)
            ),
        })
        .collect()
}

/// How often a quest starts over.
fn window_name(hours: i64) -> String {
    match hours {
        HOURS_PER_DAY => text("que_freq_daily"),
        HOURS_PER_WEEK => text("que_freq_weekly"),
        _ => format!("{hours} h"),
    }
}

impl Answer {
    fn list(&self) -> List {
        let count = |count: usize| number(count as i64);
        List {
            configured: count(self.definitions.len()),
            active: count(
                self.definitions
                    .iter()
                    .filter(|quest| quest.enabled)
                    .count(),
            ),
            claimed: number(self.total_claimed),
            quests: self
                .definitions
                .iter()
                .map(|quest| self.row(quest))
                .collect(),
        }
    }

    fn row(&self, quest: &Quest) -> Row {
        let before = quest.prerequisite_quest_id.as_ref();
        let before =
            before.and_then(|before| self.definitions.iter().find(|quest| quest.id == *before));
        Row {
            id: quest.id.clone(),
            name: format!("{} {}", quest.emoji, quest.name).trim().to_string(),
            description: quest.description.clone(),
            is_on: quest.enabled,
            window: window_name(quest.window_hours),
            objective: name_of(&quest.objective),
            locked_by: before.map(|before| text_with("quz_locked_by", &[("name", &before.name)])),
            target: format!("{} {}", text("que_target_label"), number(quest.target)),
            rewards: quest.reward_summary(),
            participants: text_with(
                "que_participations",
                &[("count", &number(quest.participants))],
            ),
        }
    }
}

impl Quest {
    /// Those this page knows how to show.
    fn rewards(&self) -> Vec<Reward> {
        self.rewards
            .iter()
            .flatten()
            .filter_map(|reward| serde_json::from_value(reward.clone()).ok())
            .collect()
    }

    fn reward_summary(&self) -> String {
        let mut parts = Vec::new();
        if self.reward_coins > 0 {
            parts.push(format!("{} coins", number(self.reward_coins)));
        }
        if self.reward_xp > 0 {
            let xp = text("quz_rew_rpg_xp");
            parts.push(format!("{} {xp}", number(self.reward_xp)));
        }
        for reward in self.rewards() {
            parts.push(match (&reward, reward.name()) {
                (Reward::LevelXp { amount }, _) => format!("{} XP", number(*amount)),
                (_, name) => name.map(text).unwrap_or_default(),
            });
        }
        if parts.is_empty() {
            "—".to_string()
        } else {
            parts.join(" · ")
        }
    }
}
