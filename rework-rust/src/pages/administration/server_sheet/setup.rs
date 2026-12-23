//! What the server uses of the bot and what it pays for; what its moderation
//! did; what an administrator of the bot did to it.
use runique::prelude::*;

use super::answer::{Access, Aegis, Decision, Module, Sheet, Totals, Vision};
use crate::{
    guild::modules,
    pages::{
        administration::figures::{Fact, NOTHING, ago, compact, day, share},
        dashboard::shared::{
            icon_names::known_icon,
            local_dates::LocalDate,
            translated_texts::{number, text, text_with},
        },
    },
};

const FREE_PLAN: &str = "FREE";
/// For a module the registry gives no icon we have.
const USUAL_ICON: &str = "package";

#[derive(Serialize)]
pub struct Setup {
    count: String,
    modules: Vec<Used>,
    /// The names of those turned off, in a sentence.
    disabled: Option<String>,
    access: Option<Plan>,
}

#[derive(Serialize)]
struct Used {
    name: String,
    icon: String,
    about: String,
}

#[derive(Serialize)]
struct Plan {
    name: String,
    is_free: bool,
    is_ending: bool,
    facts: Vec<Fact>,
}

#[derive(Serialize)]
pub struct Moderation {
    sanctions_about: String,
    sanctions: Vec<Fact>,
    is_aegis_on: bool,
    aegis: Vec<Fact>,
    vision: Vec<Fact>,
}

#[derive(Serialize)]
pub struct Entry {
    summary: String,
    has_succeeded: bool,
    by: String,
    action: String,
    age: String,
}

impl Setup {
    pub fn of(sheet: &Sheet) -> Self {
        let (used, unused): (Vec<&Module>, Vec<&Module>) =
            sheet.modules.iter().partition(|module| module.enabled);
        let unused: Vec<String> = unused
            .into_iter()
            .map(|module| name_of(&module.name))
            .collect();
        Self {
            count: text_with(
                "cns_modules_count",
                &[
                    ("n", &number(used.len() as i64)),
                    ("total", &number(sheet.modules.len() as i64)),
                ],
            ),
            modules: used.into_iter().map(Used::of).collect(),
            disabled: (!unused.is_empty())
                .then(|| text_with("cns_modules_disabled", &[("names", &unused.join(", "))])),
            access: sheet.access.as_ref().map(Plan::of),
        }
    }
}

/// In the language of the page; its key for one withdrawn since.
fn name_of(key: &str) -> String {
    modules::find(key).map_or_else(
        || key.to_string(),
        |module| text(&format!("mod_{}_name", module.key)),
    )
}

impl Used {
    fn of(module: &Module) -> Self {
        let (about, date) = match &module.last_used_at {
            Some(date) => ("cns_module_used", Some(date)),
            None => ("cns_module_activated", module.activated_at.as_ref()),
        };
        Self {
            name: name_of(&module.name),
            icon: modules::find(&module.name)
                .and_then(|module| known_icon(&module.icon))
                .unwrap_or_else(|| USUAL_ICON.to_string()),
            about: text_with(about, &[("ago", &ago(date))]),
        }
    }
}

impl Plan {
    fn of(access: &Access) -> Self {
        let or_said = |date: Option<&DateTime<Utc>>, missing: &str| match date {
            Some(date) => day(Some(date)),
            None => LocalDate::said(text(missing)),
        };
        let or_none = |value: &Option<String>| value.clone().unwrap_or_else(|| text("cns_none"));
        Self {
            name: text_with("cns_plan_named", &[("plan", &access.plan)]),
            is_free: access.plan == FREE_PLAN,
            is_ending: access.stripe_cancel_at_period_end,
            facts: vec![
                Fact::said(
                    "cns_access_type",
                    match access.access_type.as_str() {
                        "PERMANENT" => text("cns_access_permanent"),
                        "TRIAL" => text("cns_access_trial"),
                        "SUBSCRIPTION" => text("cns_access_subscription"),
                        other => other.to_string(),
                    },
                ),
                Fact::dated(
                    "cns_access_expires",
                    or_said(access.access_expires_at.as_ref(), "cns_access_never"),
                ),
                Fact::dated("cns_access_arrived", day(access.activated_at.as_ref())),
                Fact::said("cns_code_used", or_none(&access.activation_code)),
                Fact::said(
                    "cns_access_stripe",
                    or_none(&access.stripe_subscription_status),
                ),
                Fact::dated(
                    "cns_access_next",
                    day(access.stripe_current_period_end.as_ref()),
                ),
                Fact::dated(
                    "cns_access_setup",
                    or_said(access.onboarding_completed_at.as_ref(), "cns_no"),
                ),
            ],
        }
    }
}

impl Moderation {
    pub fn of(sheet: &Sheet) -> Self {
        Self {
            sanctions_about: text_with(
                "cns_sanctions_count",
                &[("n", &number(sheet.totals.sanctions))],
            ),
            sanctions: sanctions(&sheet.totals),
            is_aegis_on: sheet.aegis.enabled,
            aegis: aegis(&sheet.aegis),
            vision: vision(&sheet.vision),
        }
    }
}

fn sanctions(totals: &Totals) -> Vec<Fact> {
    [
        ("cns_warns", totals.warns),
        ("cns_timeouts", totals.timeouts),
        ("cns_kicks", totals.kicks),
        ("cns_bans", totals.bans),
    ]
    .into_iter()
    .map(|(label, count)| Fact::said(label, number(count)))
    .collect()
}

fn aegis(aegis: &Aegis) -> Vec<Fact> {
    let threshold =
        |value: Option<f64>| value.map_or_else(|| NOTHING.to_string(), |value| value.to_string());
    let whole = |value: f64| number(value as i64);
    let mut facts = vec![
        Fact::said("cns_aegis_analyzed", compact(aegis.analyzed)),
        Fact::said(
            "cns_aegis_toxic",
            format!(
                "{} · {}",
                whole(aegis.toxic),
                share(aegis.toxic, aegis.analyzed, 1)
            ),
        ),
        Fact::said("cns_aegis_severe", whole(aegis.severe)),
        Fact::said(
            "cns_aegis_thresholds",
            format!(
                "{} · {}",
                threshold(aegis.review_threshold),
                threshold(aegis.auto_threshold)
            ),
        ),
    ];
    facts.extend(aegis.detections.iter().map(|(kind, count)| {
        let label = match kind.as_str() {
            "TOXIC" => text("cns_kind_toxic"),
            "HARASSMENT" => text("cns_kind_harassment"),
            "CONFLICT" => text("cns_kind_conflict"),
            "DISTRESS" => text("cns_kind_distress"),
            other => other.to_string(),
        };
        Fact::named(label, LocalDate::said(number(*count)))
    }));
    facts
}

fn vision(vision: &Vision) -> Vec<Fact> {
    let reviews = |status: &str| vision.reviews.get(status).copied().unwrap_or_default();
    [
        ("cns_vision_lists", vision.lists),
        ("cns_vision_images", vision.images),
        ("cns_vision_pending", reviews("PENDING")),
        ("cns_vision_confirmed", reviews("CONFIRMED")),
        ("cns_vision_dismissed", reviews("DISMISSED")),
    ]
    .into_iter()
    .map(|(label, count)| Fact::said(label, number(count)))
    .collect()
}

impl Entry {
    pub fn of(decision: &Decision) -> Self {
        let by = decision.actor_name.as_ref().unwrap_or(&decision.actor_id);
        Self {
            summary: decision.summary.clone(),
            has_succeeded: decision.outcome == "OK",
            by: by.clone(),
            action: decision.action.clone(),
            age: ago(Some(&decision.created_at)),
        }
    }
}
