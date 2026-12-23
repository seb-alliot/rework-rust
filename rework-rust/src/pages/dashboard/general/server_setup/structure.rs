//! `/dashboard/{guild_id}/setup?part=structure`: the channels, the roles and the
//! modules Kotbo can lay out at once, as `ServerTemplatePanel.svelte`. The page asks
//! for it once it is shown: the bot looks at the whole server to answer.
//! `js/pages/dashboard/general/server_setup.js` keeps the choices in order.
use runique::prelude::serde_json;
use runique::prelude::*;

use crate::{
    common::response::Failure,
    pages::dashboard::{
        configuration::{
            channels_management::choice_cards::{Card, Described, cards},
            management_center::saved_settings,
        },
        shared::{
            local_dates::{DatedText, LocalDate, Written},
            member_visit::Visit,
            translated_texts::{Texts, text, text_with, texts},
        },
    },
};

const TEMPLATE: &str = "pages/dashboard/general/server_structure.html";
/// In the order Discord shows them. The modules have a block of their own.
const SECTIONS: [(&str, &str); 11] = [
    ("access", "st_section_access"),
    ("security", "st_section_security"),
    ("staff", "st_section_staff"),
    (CAPTCHA, "st_section_captcha"),
    ("tickets", "st_section_tickets"),
    ("welcome", "st_section_welcome"),
    ("stats", "st_section_stats"),
    ("text", "st_section_text"),
    ("fun", "st_section_fun"),
    ("bots", "st_section_bots"),
    ("voice", "st_section_voice"),
];
/// Taken or left as a whole, from the choice of the verification.
const CAPTCHA: &str = "captcha";
/// What each element is plugged in: `st_wiring_…`.
const WIRINGS: [&str; 14] = [
    "staff",
    "logs",
    "tickets",
    "leveling",
    "rpg",
    "tempvoice",
    "welcome",
    "rules",
    "member",
    "captcha",
    "honeypot",
    "starboard",
    "stats",
    "autothread",
];
const MODULES: [(&str, &str, &str); 7] = [
    ("tickets", "st_module_tickets", "st_module_tickets_desc"),
    ("leveling", "st_module_leveling", "st_module_leveling_desc"),
    ("economy", "st_module_economy", "st_module_economy_desc"),
    (
        "nickname_moderation",
        "st_module_nickname_moderation",
        "st_module_nickname_moderation_desc",
    ),
    ("automod", "st_module_automod", "st_module_automod_desc"),
    (
        CHANNEL_HEALTH,
        "st_module_channel_health",
        "st_module_channel_health_desc",
    ),
    (
        "raid_protection",
        "st_verification_captcha",
        "st_verification_captcha_desc",
    ),
];
/// The only module that has nowhere to speak without its channel.
const CHANNEL_HEALTH: &str = "channel_health";
const MEMBER_ROLE: &str = "role.member";
const LANGUAGES: [(&str, &str); 2] = [("fr", "home_botlanguage_fr"), ("en", "home_botlanguage_en")];
/// How the role of the members is given.
const VERIFICATIONS: [Described; 2] = [
    (
        "arrival",
        "st_verification_autorole",
        &["st_verification_autorole_desc"],
    ),
    (
        CAPTCHA,
        "st_verification_captcha",
        &["st_verification_captcha_desc"],
    ),
];
/// What the bot speaks when nothing says it.
const USUAL_LANGUAGE: &str = "en";
/// What the script says.
const SAID: [&str; 11] = [
    "home_botlanguage_panels_failed",
    "home_botlanguage_panels_updated",
    "st_err_apply",
    "st_panel_sent",
    "st_partial_detail",
    "st_prepared_modules_cta",
    "st_prepared_modules_info",
    "st_success",
    "st_success_detail",
    "st_success_modules",
    "st_warnings_title",
];

/// What the bot answers to `/server-template`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    locale: String,
    plan: Vec<Planned>,
    #[serde(default)]
    matches: HashMap<String, Match>,
    #[serde(default)]
    inventory: Inventory,
    #[serde(default)]
    default_selection: Vec<String>,
    #[serde(default)]
    full_selection: Vec<String>,
    #[serde(default)]
    missing_permissions: Vec<String>,
    #[serde(default)]
    can_create_channels: bool,
    #[serde(default)]
    has_log_channel: bool,
    #[serde(default)]
    is_administrator: bool,
    maturity: Option<Maturity>,
    applied: Option<Applied>,
}

/// An element of the plan. The script reads it too.
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Planned {
    key: String,
    section: String,
    /// `role`, `category`, `text`, `voice` or `module`.
    kind: String,
    parent: Option<String>,
    name: String,
    wiring: Option<String>,
    /// Whom it is open to.
    #[serde(default)]
    audience: String,
    #[serde(default)]
    read_only: bool,
    /// It goes with its section.
    #[serde(default)]
    required: bool,
    module_id: Option<String>,
    /// The channel that turns this module on.
    linked_to: Option<String>,
    /// What it doesn't work without.
    depends_on: Option<String>,
}

/// What the server already has for an element.
#[derive(Deserialize, Serialize)]
struct Match {
    id: String,
    /// `ref` when Kotbo made it, `name` when its name looks like it.
    source: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Inventory {
    channels: Vec<ExistingChannel>,
    roles: Vec<ExistingRole>,
}

#[derive(Deserialize)]
struct ExistingChannel {
    id: String,
    name: String,
    kind: String,
}

#[derive(Deserialize)]
struct ExistingRole {
    id: String,
    name: String,
    #[serde(default)]
    assignable: bool,
}

#[derive(Deserialize)]
struct Maturity {
    maturity: String,
    #[serde(default)]
    reasons: Vec<String>,
}

#[derive(Deserialize)]
struct Applied {
    at: DateTime<Utc>,
    by: Option<String>,
    #[serde(default)]
    selection: Option<Vec<String>>,
}

/// What `server_structure.html` shows.
#[derive(Serialize)]
struct StructurePart {
    /// `None` when the bot refused.
    panel: Option<Panel>,
    refusal: Option<String>,
    text: Texts,
}

#[derive(Serialize)]
struct Panel {
    applied: Option<DatedText>,
    maturity: Option<ShownMaturity>,
    /// Kotbo lacks them.
    missing: Option<String>,
    is_administrator: bool,
    language: Option<Language>,
    sections: Vec<Section>,
    verification: Option<Verification>,
    modules: Vec<Module>,
    preview: Preview,
    existing: Vec<Existing>,
    rules: Rules,
}

#[derive(Serialize)]
struct ShownMaturity {
    is_takeover: bool,
    observed: Option<String>,
}

#[derive(Serialize)]
struct Language {
    note: String,
    choices: Vec<Card>,
    /// The one in use, whose card says where it comes from.
    spoken: String,
    detected: String,
    is_automatic: bool,
}

#[derive(Serialize)]
struct Section {
    id: &'static str,
    label: String,
    roles: Vec<Row>,
    /// Above the categories, as Discord shows them.
    loose: Vec<Row>,
    categories: Vec<Category>,
}

#[derive(Clone, Serialize)]
struct Category {
    key: String,
    name: String,
    channels: Vec<Row>,
}

/// A role or a channel.
#[derive(Clone, Serialize)]
struct Row {
    key: String,
    name: String,
    icon: &'static str,
    kind: String,
    wiring: Option<String>,
    is_required: bool,
    /// Who sees it and writes there, when it is worth saying.
    access: Option<Access>,
    /// The same without the role of the members, which closes nothing then.
    open_access: Option<Access>,
    /// Kotbo made it.
    is_traced: bool,
    adopts: String,
    creates: String,
}

#[derive(Clone, Serialize)]
struct Access {
    icon: &'static str,
    title: String,
}

#[derive(Serialize)]
struct Verification {
    hint: String,
    without_role: String,
    ways: Vec<Card>,
    captcha: Vec<Row>,
}

#[derive(Serialize)]
struct Module {
    key: String,
    name: String,
    description: Option<String>,
    linked_to: Option<String>,
    link: Option<String>,
    /// It has nowhere to speak without its channel.
    may_be_muted: bool,
}

#[derive(Serialize)]
struct Preview {
    loose: Vec<Row>,
    categories: Vec<Category>,
    roles: Vec<Row>,
}

/// What the server has that can be used in place of a new element.
#[derive(Serialize)]
struct Existing {
    kind: &'static str,
    options: Vec<ExistingOption>,
}

#[derive(Serialize)]
struct ExistingOption {
    id: String,
    label: String,
}

/// What the script keeps the choices in order with: JSON, but the address.
#[derive(Serialize)]
struct Rules {
    api: String,
    plan: String,
    matches: String,
    /// What is checked when it opens.
    selection: String,
    usual: String,
    full: String,
    module_names: String,
    says: String,
    can_apply: bool,
}

fn json<T: Serialize>(value: &T) -> String {
    serde_json::to_string(value).unwrap_or_default()
}

pub async fn part(engine: &AEngine, visit: Visit) -> Result<Response, Failure> {
    let (answer, zone, saved) = tokio::join!(
        visit.ask_bot_to_work_or_say::<Answer>("/server-template"),
        visit.timezone(engine),
        saved_settings::read(engine, visit.guild_id()),
    );
    let (zone, saved) = (zone?, saved?);
    let (panel, refusal) = match answer {
        Ok(answer) => {
            let applied = answer.applied.as_ref().map(|applied| {
                let by = applied.by.as_deref().unwrap_or("-");
                DatedText::said(
                    &text_with("st_applied_by", &[("user", by)]),
                    LocalDate::of(&applied.at, Written::Day, &zone),
                )
            });
            let language = saved.map(|saved| {
                Language::of(saved.language.as_deref(), saved.discord_language, &answer)
            });
            let api = format!("/api/dashboard/guilds/{}", visit.guild_id());
            (Some(Panel::of(&answer, applied, language, api)), None)
        }
        Err(refusal) => (None, Some(refusal)),
    };
    let part = StructurePart {
        panel,
        refusal,
        text: texts(super::texts::TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "structure", &part).await)
}

impl Panel {
    fn of(
        answer: &Answer,
        applied: Option<DatedText>,
        language: Option<Language>,
        api: String,
    ) -> Self {
        let plan = &answer.plan;
        let is_applied = applied.is_some();
        let row = |item: &Planned| Row::of(item, answer);
        let rows = |keeps: &dyn Fn(&Planned) -> bool| -> Vec<Row> {
            plan.iter().filter(|item| keeps(item)).map(row).collect()
        };
        let categories = |section: &str| -> Vec<Category> {
            plan.iter()
                .filter(|item| item.section == section && item.kind == "category")
                .map(|category| Category {
                    key: category.key.clone(),
                    name: category.name.clone(),
                    channels: rows(&|item| {
                        item.section == section
                            && item.parent.as_deref() == Some(category.key.as_str())
                    }),
                })
                .collect()
        };
        let sections = SECTIONS
            .into_iter()
            .filter(|(id, _)| *id != CAPTCHA)
            .map(|(id, name)| Section {
                id,
                label: text(name),
                roles: rows(&|item| item.section == id && item.kind == "role"),
                loose: rows(&|item| item.section == id && item.is_loose()),
                categories: categories(id),
            })
            .filter(|section| {
                !(section.roles.is_empty()
                    && section.loose.is_empty()
                    && section.categories.is_empty())
            })
            .collect();
        let member_role = plan
            .iter()
            .find(|item| item.key == MEMBER_ROLE)
            .map_or_else(|| "@-".to_string(), |role| format!("@{}", role.name));
        let captcha = rows(&|item| item.section == CAPTCHA);
        let modules = plan.iter().filter(|item| item.kind == "module");
        let usual = &answer.default_selection;
        let laid_out = answer
            .applied
            .as_ref()
            .and_then(|applied| applied.selection.as_ref())
            .filter(|selection| !selection.is_empty());
        Self {
            maturity: answer
                .maturity
                .as_ref()
                .filter(|_| !is_applied)
                .map(|maturity| ShownMaturity {
                    is_takeover: maturity.maturity == "established",
                    observed: (!maturity.reasons.is_empty()).then(|| {
                        let list = maturity.reasons.join(" · ");
                        text_with("stp_observed", &[("list", &list)])
                    }),
                }),
            missing: (!answer.missing_permissions.is_empty()).then(|| {
                let missing = answer.missing_permissions.join(", ");
                text_with("st_perm_missing_desc", &[("permissions", &missing)])
            }),
            is_administrator: answer.is_administrator,
            language,
            sections,
            verification: (!captcha.is_empty()).then(|| Verification {
                hint: text_with("st_verification_hint", &[("role", &member_role)]),
                without_role: text_with("st_verification_no_role", &[("role", &member_role)]),
                ways: cards(&VERIFICATIONS),
                captcha,
            }),
            modules: modules
                .clone()
                .map(|item| Module::of(item, answer))
                .collect(),
            preview: Preview {
                loose: rows(&Planned::is_loose),
                categories: SECTIONS
                    .into_iter()
                    .flat_map(|(id, _)| categories(id))
                    .collect(),
                roles: rows(&|item| item.kind == "role"),
            },
            existing: Existing::all(&answer.inventory),
            rules: Rules {
                api,
                plan: json(plan),
                matches: json(&answer.matches),
                selection: json(laid_out.unwrap_or(usual)),
                usual: json(usual),
                full: json(&answer.full_selection),
                module_names: json(&names_by_module(modules)),
                says: json(&texts(&SAID)),
                can_apply: !is_applied && answer.can_create_channels,
            },
            applied,
        }
    }
}

/// As the answer to the setup names them.
fn names_by_module<'a>(modules: impl Iterator<Item = &'a Planned>) -> HashMap<&'a str, String> {
    modules
        .filter_map(|item| Some((item.module_id.as_deref()?, item.module_name())))
        .collect()
}

impl Planned {
    fn is_loose(&self) -> bool {
        self.parent.is_none() && matches!(self.kind.as_str(), "text" | "voice")
    }

    /// Its texts, the name then what it does.
    fn module_texts(&self) -> Option<(&'static str, &'static str)> {
        MODULES
            .into_iter()
            .find(|(id, ..)| self.module_id.as_deref() == Some(*id))
            .map(|(_, name, description)| (name, description))
    }

    fn module_name(&self) -> String {
        self.module_texts()
            .map_or_else(|| self.name.clone(), |(name, _)| text(name))
    }

    /// `audience`: the one it really has.
    fn access_for(&self, audience: &str) -> Option<Access> {
        let is_open = audience == "everyone";
        if is_open && !self.read_only {
            return None;
        }
        let audience = match audience {
            "staff" => Some("st_audience_staff"),
            "member" => Some("st_audience_member"),
            "pending" => Some("st_audience_pending"),
            "everyone" => Some("st_audience_everyone"),
            _ => None,
        };
        let read_only = self.read_only.then_some("st_readonly");
        Some(Access {
            icon: if is_open { "eye" } else { "lock" },
            title: audience
                .into_iter()
                .chain(read_only)
                .map(text)
                .collect::<Vec<_>>()
                .join(" · "),
        })
    }
}

impl Row {
    fn of(item: &Planned, answer: &Answer) -> Self {
        let is_role = item.kind == "role";
        let name = if is_role {
            format!("@{}", item.name)
        } else {
            item.name.clone()
        };
        let wiring = item.wiring.as_deref();
        // Without the role of the members, nothing is closed to anyone.
        let audience = match item.audience.as_str() {
            "member" => "everyone",
            audience => audience,
        };
        Self {
            key: item.key.clone(),
            icon: match item.kind.as_str() {
                "voice" => "mic",
                "role" => "shield",
                "category" => "chevron-down",
                _ => "hash",
            },
            kind: item.kind.clone(),
            wiring: wiring
                .filter(|wiring| WIRINGS.contains(wiring))
                .map(|wiring| text(&format!("st_wiring_{wiring}"))),
            is_required: item.required,
            access: (!is_role)
                .then(|| item.access_for(&item.audience))
                .flatten(),
            open_access: (!is_role).then(|| item.access_for(audience)).flatten(),
            is_traced: answer
                .matches
                .get(&item.key)
                .is_some_and(|found| found.source == "ref"),
            adopts: text_with("stp_adopt_for", &[("name", &item.name)]),
            creates: text_with("stp_adopt_create", &[("name", &name)]),
            name,
        }
    }
}

impl Module {
    fn of(item: &Planned, answer: &Answer) -> Self {
        let channel = item
            .linked_to
            .as_deref()
            .and_then(|key| answer.plan.iter().find(|item| item.key == key));
        Self {
            key: item.key.clone(),
            name: item.module_name(),
            description: item
                .module_texts()
                .map(|(_, description)| text(description)),
            linked_to: item.linked_to.clone(),
            link: channel.map(|channel| {
                let channel = format!("#{}", channel.name);
                text_with("st_module_linked", &[("channel", &channel)])
            }),
            may_be_muted: item.module_id.as_deref() == Some(CHANNEL_HEALTH)
                && !answer.has_log_channel,
        }
    }
}

impl Existing {
    fn all(inventory: &Inventory) -> Vec<Self> {
        let option = |id: &str, name: &str| ExistingOption {
            id: id.to_string(),
            label: text_with("stp_adopt_use", &[("name", name)]),
        };
        let channels = |kind: &'static str| Self {
            kind,
            options: inventory
                .channels
                .iter()
                .filter(|channel| channel.kind == kind)
                .map(|channel| option(&channel.id, &channel.name))
                .collect(),
        };
        vec![
            channels("text"),
            channels("voice"),
            Self {
                kind: "role",
                options: inventory
                    .roles
                    .iter()
                    .filter(|role| role.assignable)
                    .map(|role| option(&role.id, &format!("@{}", role.name)))
                    .collect(),
            },
        ]
    }
}

impl Language {
    fn of(chosen: Option<&str>, detected: Option<&str>, answer: &Answer) -> Self {
        let spoken = chosen.or(detected).unwrap_or(USUAL_LANGUAGE);
        let detected = detected
            .and_then(|detected| LANGUAGES.into_iter().find(|(code, _)| *code == detected))
            .map(|(_, name)| text(name));
        Self {
            note: text(if answer.applied.is_some() {
                "home_botlanguage_hint"
            } else if answer.locale == "en" {
                "st_locale_notice_en"
            } else {
                "st_locale_notice"
            }),
            choices: LANGUAGES
                .into_iter()
                .map(|(code, name)| Card {
                    value: code,
                    label: text(name),
                    hints: (code == spoken)
                        .then(|| {
                            text(if chosen.is_some() {
                                "home_botlanguage_mode_manual"
                            } else {
                                "home_botlanguage_mode_auto"
                            })
                        })
                        .into_iter()
                        .collect(),
                })
                .collect(),
            spoken: spoken.to_string(),
            detected: detected.map_or_else(
                || text("home_botlanguage_detected_none"),
                |name| text_with("home_botlanguage_detected", &[("lang", &name)]),
            ),
            is_automatic: chosen.is_none(),
        }
    }
}
