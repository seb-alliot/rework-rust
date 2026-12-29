//! `/dashboard/{guild_id}/setup?part=structure`: the channels, the roles and the
//! modules Kotbo can lay out at once, as `ServerTemplatePanel.svelte`. The page asks
//! for it once it is shown: the whole server is looked at to answer.
//! `pages/dashboard/general/server_setup/server_setup.js` keeps the choices in order.
mod bot_answers;
mod languages;
mod modules;
mod planned_rows;

use runique::{
    prelude::{serde_json, *},
    translation::t,
};

use base_web::response::Failure;
use bot_answers::{Answer, Planned};
use dashboard_frame::visit::member_visit::Visit;
use languages::{Language, VERIFICATIONS, Verification};
use modules::{Module, names_by_module};
use page_channels_management::choice_cards::cards;
use page_management_center::saved_settings;
use planned_rows::{Category, Existing, Row};
use tools::writing::{
    kept_texts::kept_texts,
    local_dates::{DatedText, LocalDate, Written},
    translated_texts::{Texts, text, text_with},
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

/// The only module that has nowhere to speak without its channel.
const CHANNEL_HEALTH: &str = "channel_health";

const MEMBER_ROLE: &str = "role.member";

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

/// What `server_structure.html` shows.
#[derive(Serialize)]
struct StructurePart {
    /// `None` when it was refused.
    panel: Option<Panel>,
    refusal: Option<String>,
    text: &'static Texts,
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
struct Section {
    id: &'static str,
    label: String,
    roles: Vec<Row>,
    /// Above the categories, as Discord shows them.
    loose: Vec<Row>,
    categories: Vec<Category>,
}

#[derive(Serialize)]
struct Preview {
    loose: Vec<Row>,
    categories: Vec<Category>,
    roles: Vec<Row>,
}

/// What the script keeps the choices in order with, as JSON.
#[derive(Serialize)]
struct Rules {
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

/// The error is what to tell the member.
async fn read_plan(engine: &AEngine, visit: &Visit) -> Result<Answer, String> {
    let plan = guild_server_template::plan_for(&engine.db, &visit.member).await;
    let answer = plan.and_then(|plan| Ok(serde_json::from_value(plan)?));
    answer.map_err(|failure: Failure| {
        let unexpected = || t("api.unexpected_error").into_owned();
        failure.said().unwrap_or_else(unexpected)
    })
}

pub async fn show_structure(engine: &AEngine, visit: Visit) -> Result<Response, Failure> {
    let (answer, zone, saved) = tokio::join!(
        read_plan(engine, &visit),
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
            (Some(Panel::of(&answer, applied, language)), None)
        }
        Err(refusal) => (None, Some(refusal)),
    };
    let part = StructurePart {
        panel,
        refusal,
        text: kept_texts(super::texts::TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "structure", &part).await)
}

impl Panel {
    fn of(answer: &Answer, applied: Option<DatedText>, language: Option<Language>) -> Self {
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
                plan: json(plan),
                matches: json(&answer.matches),
                selection: json(laid_out.unwrap_or(usual)),
                usual: json(usual),
                full: json(&answer.full_selection),
                module_names: json(&names_by_module(modules)),
                says: json(&kept_texts(&SAID)),
                can_apply: !is_applied && answer.can_create_channels,
            },
            applied,
        }
    }
}
