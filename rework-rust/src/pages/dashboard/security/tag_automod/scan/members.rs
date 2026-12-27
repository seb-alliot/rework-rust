//! The members the rules touch today.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, from_value, json},
        *,
    },
};

use super::Answer;
use crate::{
    Asked, TAB,
    labels::{action_label, trigger_label},
    show,
    writes::{rules_in, sent_field},
};
use base_bot::presence;
use base_web::response::Failure;
use dashboard_frame::{
    security::{
        answers::{from_bot, in_place_of},
        filter_tabs::filter_page,
    },
    visit::member_visit::{OwnVisit, Visit, render_page},
};
use form_shared::{settings_parts::field_text, why_refused};
use tools::{
    forms::htmx_forms::{check_action, is_from_htmx, refused, with_failure_message},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

const SCAN: &str = "pages/dashboard/security/_tag_scan.html";

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Match {
    user_id: String,
    username: String,
    display_name: String,
    avatar_url: String,
    pub(super) tag: Option<String>,
    rule_name: Option<String>,
    trigger: Option<String>,
    action: Option<String>,
}

/// What `_tag_scan.html` shows.
#[derive(Serialize)]
struct Scan {
    /// The `id` of the part it takes the place of.
    place: &'static str,
    has_failed: bool,
    counts: Vec<Count>,
    /// Said when nobody is touched.
    nobody: String,
    note: String,
    members: Vec<Touched>,
    more: String,
    /// The button that applies the settings to them: `None` in the assistant.
    applies: Option<Applies>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Count {
    label: String,
    value: u64,
}

#[derive(Serialize)]
struct Touched {
    name: String,
    avatar: String,
    about: String,
    action: String,
}

#[derive(Serialize)]
struct Applies {
    is_ready: bool,
    /// Only notes in the journal: nothing to confirm.
    is_testing: bool,
    question: String,
}

impl Scan {
    fn of(place: &'static str, found: Option<Answer>, touched: fn(&Match) -> Touched) -> Self {
        let has_failed = found.is_none();
        let found = found.unwrap_or_default();
        let count = |label: &str, value: u64| Count {
            label: text(label),
            value,
        };
        Self {
            place,
            has_failed,
            counts: vec![
                count("tam_wiz_prev_scanned", found.scanned),
                count("tam_wiz_prev_with_tag", found.with_tag),
                count("tam_wiz_prev_matching", found.total as u64),
            ],
            nobody: String::new(),
            note: String::new(),
            members: found.matches.iter().map(touched).collect(),
            more: String::new(),
            applies: None,
            text: kept_texts(&[
                "tam_wiz_prev_failed",
                "tam_scan_test_note",
                "tam_scan_apply",
            ]),
        }
    }
}

/// `POST /security/filters/tags/scan`: who the settings touch today.
pub async fn scan_server(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    if !is_from_htmx(&request.headers) {
        return Ok(Redirect::to(&filter_page(visit.guild_id(), TAB)).into_response());
    }
    let found = match check_action(&request).await {
        Ok(()) => match scanned(&visit, &json!({})).await {
            Ok(found) => Some(found),
            // Not "nobody": the bot looked at no one.
            Err(why) if presence::is_silent() => {
                let page = filter_page(visit.guild_id(), TAB);
                return Ok(refused(&request, why, &page).await);
            }
            Err(_) => None,
        },
        Err(_) => None,
    };
    let total = found.as_ref().map_or(0, |found| found.total);
    let is_testing = sent_field(&request, "testing") == "1";
    let mut scan = Scan::of("tag-scan-result", found, |member| {
        let trigger = member.trigger.as_deref().map(trigger_label);
        let why = member.rule_name.clone().or(trigger).unwrap_or_default();
        Touched {
            name: member.display_name.clone(),
            avatar: member.avatar_url.clone(),
            about: format!("{} · {why}", member.tag.as_deref().unwrap_or_default()),
            action: member
                .action
                .as_deref()
                .map(action_label)
                .unwrap_or_default(),
        }
    });
    if total == 0 {
        scan.nobody = text("tam_scan_none");
    }
    let count = total.to_string();
    let title = text_with("tam_scan_confirm_title", &[("count", &count)]);
    scan.applies = Some(Applies {
        is_ready: total > 0,
        is_testing,
        question: format!("{title}\n{}", text("tam_scan_confirm_desc")),
    });
    Ok(render_page(request, SCAN, None, "scan", &scan))
}

/// `POST /security/filters/tags/rescan`: applies the settings to them.
pub async fn apply_to_server(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let page = filter_page(visit.guild_id(), TAB);
    let started = match check_action(&request).await {
        Ok(()) => visit
            .send_to_bot(Method::POST, "/tag-automod/rescan", &json!({}))
            .await
            .map_err(from_bot),
        Err(why) => Err(why),
    };
    let started = match started {
        Ok(started) => started,
        Err(why) => return Ok(refused(&request, why, &page).await),
    };
    if !is_from_htmx(&request.headers) {
        return Ok(Redirect::to(&page).into_response());
    }
    let count = started.get("count").and_then(Value::as_u64).unwrap_or(0);
    let said = text_with("tam_scan_started", &[("count", &count.to_string())]);
    let parts = show(&engine, &visit, request, Asked::default()).await?;
    Ok(with_failure_message(parts, &said))
}

/// `POST /security/filters/tags/preview`: who the rule of the assistant touches. It
/// is sent by the form of the assistant, whose answer goes elsewhere.
pub async fn preview_rule(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    if !is_from_htmx(&request.headers) {
        return Ok(Redirect::to(&filter_page(visit.guild_id(), TAB)).into_response());
    }
    let found = previewed(&visit, &request).await.ok();
    let more = found
        .as_ref()
        .map_or(0, |found| found.total.saturating_sub(found.matches.len()));
    let has_any = found.as_ref().is_some_and(|found| found.total > 0);
    let mut scan = Scan::of("tag-preview", found, |member| Touched {
        name: member.display_name.clone(),
        avatar: member.avatar_url.clone(),
        about: format!(
            "@{} · {}",
            member.username,
            member.tag.as_deref().unwrap_or_default()
        ),
        action: String::new(),
    });
    if has_any {
        scan.note = text(if sent_field(&request, "effect") == "ALLOW" {
            "tam_wiz_prev_allow_note"
        } else {
            "tam_wiz_prev_block_note"
        });
    } else {
        scan.nobody = text("tam_wiz_prev_none");
    }
    if more > 0 {
        scan.more = text_with("tam_wiz_prev_more", &[("count", &more.to_string())]);
    }
    let fragment = render_page(request, SCAN, None, "scan", &scan);
    let mut fragment = in_place_of("#tag-preview", fragment);
    fragment
        .headers_mut()
        .insert("hx-reselect", HeaderValue::from_static("#tag-preview"));
    Ok(fragment)
}

async fn previewed(visit: &Visit, request: &Page) -> Result<Answer, Failure> {
    let mut scans = Vec::new();
    for mut rule in rules_in(request)? {
        if field_text(rule.forms(), "name").is_empty() {
            rule.add_value("name", "draft");
        }
        let rule = match ValidationForm::try_form(rule, request).await {
            Ok(rule) => rule,
            Err(rule) => return Err(why_refused(rule.forms())),
        };
        scans.push(scanned(visit, &json!({ "draft": rule.draft() })).await?);
    }
    Ok(merged(scans))
}

/// Asks the bot, once what was sent is checked.
pub(super) async fn scanned(visit: &Visit, body: &Value) -> Result<Answer, Failure> {
    let answer = visit
        .send_to_bot(Method::POST, "/tag-automod/scan", body)
        .await
        .map_err(from_bot)?;
    Ok(from_value(answer)?)
}

/// The scans of several tags as one: a member aimed at twice counts once.
fn merged(scans: Vec<Answer>) -> Answer {
    let mut all = Answer::default();
    for scan in scans {
        all.scanned = all.scanned.max(scan.scanned);
        all.with_tag = all.with_tag.max(scan.with_tag);
        all.total += scan.total;
        for member in scan.matches {
            if all
                .matches
                .iter()
                .any(|seen| seen.user_id == member.user_id)
            {
                all.total -= 1;
            } else {
                all.matches.push(member);
            }
        }
    }
    all
}
