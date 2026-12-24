//! What is written from the appeals and from the permissions waiting for an
//! approval. The bot decides on both: it lifts the bans, writes to the members and
//! gives the roles; it checks who may.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};
use urlencoding::encode;

use super::{
    ADMIN_APPROVAL,
    history::Asked,
    writes::{Place, answer, in_path, sent, setting},
};
use crate::{
    common::response::Failure,
    formulaires::security::{Kind, Written},
    guild::moderation::ban_appeals,
    pages::dashboard::{
        security::{answers::from_bot, settings_cards::read_sent},
        shared::{
            htmx_forms::{check_action, check_token},
            member_visit::{OwnVisit, Visit},
            translated_texts::text,
        },
    },
};

/// The sanctions that may be contested.
const CONTESTABLE: [&str; 6] = ["WARN", "TIMEOUT", "KICK", "SOFTBAN", "TEMP_BAN", "BAN"];
/// The most days before another appeal.
const LONGEST_COOLDOWN: f64 = 365.0;

async fn ask_bot(visit: &Visit, request: &Page, path: &str, body: &Value) -> Result<(), Failure> {
    check_token(request)?;
    let answer = visit.send_to_bot(Method::POST, path, body).await;
    answer.map(|_| ()).map_err(from_bot)
}

/// What the member wrote for the one who appeals, if anything.
fn reason(request: &Page) -> Option<&str> {
    let reason = sent(request, "reason").trim();
    (!reason.is_empty()).then_some(reason)
}

fn missing(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &text(why))
}

/// Adds `reason` to `body` under `name`, when there is one.
fn with_reason(mut body: Value, name: &str, reason: Option<&str>) -> Value {
    if let Some(reason) = reason {
        body[name] = json!(reason);
    }
    body
}

/// `POST /security/sanctions/appeals/{appeal_id}/items/{item_id}`: the verdict on
/// one of the sanctions contested. The appeal stays open.
pub async fn decide_item(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let (appeal, item) = (in_path(&request, "appeal_id"), in_path(&request, "item_id"));
    let outcome = sent(&request, &format!("outcome-{item}"));
    let body = with_reason(json!({ "outcome": outcome }), "note", reason(&request));
    let path = format!("/appeals/{}/items/{}", encode(&appeal), encode(&item));
    let decided = ask_bot(&visit, &request, &path, &body).await;
    let said = decided.map(|()| Some(text("ba_item_applied")));
    let place = Place::of(&request);
    answer(&engine, &visit, request, place, said).await
}

/// `POST /security/sanctions/appeals/{appeal_id}/{step}`: `decide` on the whole
/// appeal, or ask the member for more with `info`.
pub async fn decide_appeal(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let appeal = in_path(&request, "appeal_id");
    let path = format!("/appeals/{}", encode(&appeal));
    let said = match request.get_path("step") {
        Some("decide") => decide(&visit, &request, &path).await,
        Some("info") => match reason(&request) {
            None => Err(missing("ba_ask_question")),
            Some(question) => {
                let (path, body) = (
                    format!("{path}/request-info"),
                    json!({ "question": question }),
                );
                let asked = ask_bot(&visit, &request, &path, &body).await;
                asked.map(|()| "ba_info_sent")
            }
        },
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let said = said.map(|said| Some(text(said)));
    let place = Place::of(&request);
    // Decided, it leaves the list it was opened in.
    let place = Place {
        asked: place.asked.without(&["appeal"]),
        ..place
    };
    answer(&engine, &visit, request, place, said).await
}

async fn decide(visit: &Visit, request: &Page, path: &str) -> Result<&'static str, Failure> {
    let decision = sent(request, "decision");
    let is_accepted = decision == "ACCEPTED";
    let reason = reason(request);
    if !is_accepted && reason.is_none() {
        return Err(missing("ba_reason_required"));
    }
    let nothing = StrMap::new();
    let fields = request.prisme.checked_data().unwrap_or(&nothing);
    let outcomes: Map<String, Value> = fields
        .iter()
        .filter_map(|(name, value)| {
            Some((name.strip_prefix("outcome-")?.to_string(), json!(value)))
        })
        .collect();
    let body = json!({ "decision": decision, "outcomes": outcomes });
    let body = with_reason(body, "reason", reason);
    ask_bot(visit, request, &format!("{path}/decide"), &body).await?;
    Ok(if is_accepted {
        "ba_accepted_toast"
    } else {
        "ba_denied_toast"
    })
}

/// `POST /security/sanctions/blacklist/{user_id}/remove`: the member may appeal
/// again.
pub async fn allow_again(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let user_id = in_path(&request, "user_id");
    let removed = match check_action(&request).await {
        Ok(()) => ban_appeals::remove_from_blacklist(&engine, &visit.member, &user_id).await,
        Err(why) => Err(why),
    };
    let said = removed.map(|()| Some(text("ba_blacklist_removed")));
    let place = Place::of(&request);
    answer(&engine, &visit, request, place, said).await
}

/// `POST /security/sanctions/admin-approval/{request_id}`
pub async fn decide_approval(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = in_path(&request, "request_id");
    let decision = json!({ "decision": sent(&request, "decision") });
    let body = with_reason(decision, "reason", reason(&request));
    let path = format!("/admin-lock/{}/decide", encode(&id));
    let decided = ask_bot(&visit, &request, &path, &body).await;
    let place = Place {
        tab: ADMIN_APPROVAL,
        asked: Asked::default(),
    };
    answer(&engine, &visit, request, place, decided.map(|()| None)).await
}

/// Writes the settings of the appeals. Turning them on or off is for the bot, which
/// then takes them all.
pub(super) async fn write_config(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
) -> Result<(), Failure> {
    let levels = ["LOW", "MEDIUM", "HIGH"].map(str::to_string).to_vec();
    let kinds = CONTESTABLE.map(str::to_string).to_vec();
    let asked = [
        ("enabled", Kind::Switch),
        ("formId", Kind::Text),
        ("staffChannelId", Kind::Text),
        ("inviteChannelId", Kind::Text),
        ("notifyOnBanDM", Kind::Switch),
        ("appealVerification", Kind::Switch),
        (
            "appealVerificationLevel",
            Kind::Choice(levels, Written::Text),
        ),
        ("appealSaveIp", Kind::Switch),
        ("appealSaveDevice", Kind::Switch),
        ("cooldownDays", Kind::Whole { min: 0, max: 365 }),
        ("appealableTypes", Kind::List(Some(kinds))),
        ("maxSanctionsPerAppeal", Kind::Whole { min: 1, max: 10 }),
        ("appealWindowDays", Kind::Whole { min: 0, max: 3650 }),
        ("notifyOnSanctionDM", Kind::Switch),
        ("excludeIssuingModerator", Kind::Switch),
        ("notifyIssuingModerator", Kind::Switch),
        ("welcomeText", Kind::Text),
        ("acceptMessage", Kind::Text),
        ("denyMessage", Kind::Text),
    ];
    let mut config = read_sent(request, [], asked.map(setting).into()).await?;
    for name in ["formId", "staffChannelId", "inviteChannelId"] {
        if config[name] == "" {
            config[name] = Value::Null;
        }
    }
    // A kind left to the usual settings isn't kept.
    let by_kind = |name: &str, read: fn(&str) -> Option<Value>| {
        let kept = CONTESTABLE.iter().filter_map(|kind| {
            let value = read(sent(request, &format!("{name}-{kind}")))?;
            Some((ToString::to_string(kind), value))
        });
        let kept: Map<String, Value> = kept.collect();
        if kept.is_empty() {
            Value::Null
        } else {
            Value::Object(kept)
        }
    };
    let cooldowns = by_kind("cooldown", |days| {
        let days = days.trim().parse::<f64>().ok()?;
        let is_one = days.is_finite() && days >= 0.0;
        is_one.then(|| json!(days.round().min(LONGEST_COOLDOWN) as i64))
    });
    let forms = by_kind("form", |id| (!id.is_empty()).then(|| json!(id)));
    config.insert("cooldownByType".to_string(), cooldowns);
    config.insert("formIdByType".to_string(), forms);
    if sent(request, "createDefaultForm") == "true" {
        config.insert("createDefaultForm".to_string(), json!(true));
    }

    let config = Value::Object(config);
    let member = &visit.member;
    if ban_appeals::turns_module(&engine.db, member, &config).await? {
        let sent = visit
            .send_to_bot(Method::PUT, "/appeals/config", &config)
            .await;
        return sent.map(|_| ()).map_err(from_bot);
    }
    ban_appeals::save_settings(engine, member, &config).await?;
    Ok(())
}
