//! The last screen: what was set up, then the plan that opens the rest, a code, or the
//! way to the dashboard; `steps/checkout.js` shows what the member answered.
mod offer;

use runique::prelude::*;

use self::offer::{Offer, track_label};
use crate::{
    PATH,
    screen_frame::Frame,
    track_list::{TRACKS, Track},
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use forms_billing::PlanCheckout;
use forms_server_settings::SetupCode;
use guild_billing::status;
use guild_onboarding as saved_setup;
use page_billing::Status;
use tools::{
    answers::route_answers::read_answer,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, labeled, text},
    },
};

const TEMPLATE: &str = "pages/dashboard/onboarding/steps/checkout.html";
/// Where a plan is paid for, from the page of the billing as from here.
const BILLING: &str = "/billing";

/// What the structure step made: its name, its text and its icon.
const FIGURES: [(&str, &str, &str); 4] = [
    ("roles", "onb_recap_roles", "shield"),
    ("categories", "onb_recap_categories", "folder"),
    ("channels", "onb_recap_channels", "message-circle"),
    ("modules", "onb_recap_modules", "toggle-right"),
];

/// What each step settled: the step, its icon, its name and what is said of it.
const LINES: [(&str, &str, &str, &str); 11] = [
    (
        "structure",
        "layout-grid",
        "obx_rc_structure",
        "obx_rc_structure_v",
    ),
    (
        "moderation",
        "shield",
        "obx_rc_moderation",
        "obx_rc_moderation_v",
    ),
    ("logs", "scroll", "onb_step_logs", "obx_rc_logs_v"),
    (
        "greeting",
        "door-open",
        "obx_rc_welcome",
        "obx_rc_welcome_v",
    ),
    ("rules", "book-open", "obx_rc_rules", "obx_rc_rules_v"),
    ("tickets", "inbox", "obx_rc_support", "obx_rc_support_v"),
    ("levels", "crown", "obx_rc_progress", "obx_rc_progress_v"),
    ("economy", "coins", "onb_step_economy", "obx_rc_currency_v"),
    (
        "animation",
        "target",
        "onb_step_animation",
        "obx_rc_quests_v",
    ),
    ("staff", "users", "onb_step_staff", "obx_rc_staff_v"),
    ("mcp", "command", "onb_step_mcp", "obx_rc_mcp_v"),
];

const TEXTS: &[&str] = &[
    "common_reason_fill_field",
    "obx_apply",
    "obx_co_checking",
    "obx_co_code",
    "obx_co_code_ph",
    "obx_co_dashboard",
    "obx_co_free",
    "obx_co_have_code",
    "obx_co_lead",
    "obx_co_month",
    "obx_co_opening",
    "obx_co_pro_summary_title",
    "obx_co_stripe",
    "obx_co_title",
    "obx_co_trial_banner_desc",
    "obx_co_year",
    "obx_rc_dormant",
    "obx_rc_dormant_desc",
    "onb_recap_add",
    "onb_recap_missing_hint",
    "onb_recap_missing_title",
];

/// What `steps/checkout.js` says.
const SAID: &[&str] = &[
    "obx_co_checkout_failed",
    "obx_rc_because",
    "onb_checkout_code_activated",
    "onb_checkout_code_failed",
    "onb_checkout_save_failed",
    "onb_recap_settings",
    "onb_save_pending_failed",
];

#[derive(Serialize)]
struct CheckoutScreen {
    address: String,
    /// Where the plan is paid for.
    billing: String,
    checkout_form: &'static str,
    code_form: &'static str,
    frame: Frame,
    figures: Vec<Figure>,
    lines: Vec<Line>,
    tracks: Vec<LeftTrack>,
    /// Said instead of a plan: nothing is sold here, or the server has its access.
    notice: Option<Notice>,
    /// The only way to a payment.
    offer: Option<Offer>,
    said: &'static Texts,
    text: &'static Texts,
}

/// A number written by the script under `name`.
#[derive(Serialize)]
struct Figure {
    name: &'static str,
    label: String,
    icon: &'static str,
}

#[derive(Serialize)]
struct Line {
    step: &'static str,
    label: String,
    /// `{count}` is written by the script.
    value: String,
    icon: &'static str,
}

/// A track to add when it was left aside.
#[derive(Serialize)]
struct LeftTrack {
    key: &'static str,
    label: String,
    outcome: String,
    icon: &'static str,
    /// The name of its button.
    adds: String,
}

#[derive(Serialize)]
struct Notice {
    title: String,
    description: String,
}

pub async fn show_checkout(engine: &AEngine, visit: Visit) -> Result<Response, Failure> {
    let (billing, is_free_to_end) = tokio::join!(
        read_answer::<Status>(status::read_for(engine, &visit.member)),
        saved_setup::is_free_to_end(&engine.db, visit.guild_id()),
    );
    let is_free_to_end = is_free_to_end?;
    let notice = match &billing {
        Some(billing) if !billing.enabled => {
            Some(Notice::of("obx_co_no_billing", "obx_co_no_billing_desc"))
        }
        _ if is_free_to_end => Some(Notice::of("obx_co_access", "obx_co_access_desc")),
        _ => None,
    };
    let offer = match (&notice, &billing) {
        (None, Some(billing)) => Offer::of(billing),
        _ => None,
    };
    let screen = CheckoutScreen {
        address: link_to(visit.guild_id(), PATH),
        billing: link_to(visit.guild_id(), BILLING),
        checkout_form: PlanCheckout::NAME,
        code_form: SetupCode::NAME,
        frame: Frame::of("checkout"),
        figures: FIGURES
            .into_iter()
            .map(|(name, label, icon)| Figure {
                name,
                label: text(label),
                icon,
            })
            .collect(),
        lines: LINES
            .into_iter()
            .map(|(step, icon, label, value)| Line {
                step,
                label: text(label),
                value: text(value),
                icon,
            })
            .collect(),
        tracks: TRACKS.iter().map(LeftTrack::of).collect(),
        notice,
        offer,
        said: kept_texts(SAID),
        text: kept_texts(TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "screen", &screen).await)
}

impl LeftTrack {
    fn of(track: &Track) -> Self {
        let label = track_label(track);
        Self {
            key: track.key,
            outcome: text(&format!("onb_track_{}_outcome", track.key)),
            icon: track.icon,
            adds: labeled(text("onb_recap_add"), &label),
            label,
        }
    }
}

impl Notice {
    fn of(title: &str, description: &str) -> Self {
        Self {
            title: text(title),
            description: text(description),
        }
    }
}
