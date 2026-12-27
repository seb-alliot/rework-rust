//! What the page of AegisAI writes. Its settings are written here; trying a sentence
//! and deciding a detection stay with the bot, which asks AegisAI and acts on
//! Discord.
use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    Answer, Asked, PATH, Scale, emotion_label, points, settings::offer, show, topic_label, zone_of,
};
use base_bot::presence;
use base_web::response::Failure;
use dashboard_frame::{
    security::answers::{from_bot, show_page_again},
    visit::member_visit::{OwnVisit, Visit},
};
use guild_automod::{aegis, formulaires::AegisSettings};
use tools::{
    forms::htmx_forms::{
        check_action, check_token, is_from_htmx, refused, saved_form, with_failure_message,
    },
    page::page_links::link_to,
    writing::translated_texts::text,
};

pub(super) use tools::forms::htmx_forms::sent_field;

/// `POST /security/aegis?sub=…`: the settings, or the modules drawn from it.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    aegis::check_write(&engine.db, &visit.member).await?;
    let Query(asked) = asked.unwrap_or_default();
    let page = asked.address(visit.guild_id());
    // Its lists keep the channels saved before, even gone from Discord.
    // Without the bot, nothing is saved, as before the port: the defaults would
    // take the place of the lists it keeps.
    let Some(mut answer) = visit.ask_bot::<Answer>("/aegis").await else {
        let why = Failure::refused(StatusCode::BAD_GATEWAY, &presence::why_refused());
        return Ok(refused(&request, why, &page).await);
    };
    let config = answer.take_config();
    let is_in_modules = asked.sub.as_deref() == Some("modules");
    let mut form = request.form::<AegisSettings>(AegisSettings::NAME);
    form.keep_shown(is_in_modules);
    offer(&visit, &config, &mut form, is_in_modules).await;
    let written = aegis::save_sent(&engine, &visit.member, form, &request).await;
    if let Err(why) = written {
        return Ok(refused(&request, why, &page).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(show_page_again(&request, Some("aegis_saved"), &page).await);
    }
    let parts = show(&engine, &visit, request, asked, None).await?;
    Ok(saved_form(parts))
}

/// `POST /security/aegis/{change}`: `switch` turns it on or off, `consent` says
/// whether the messages may train the model, `start` does both the first time.
pub async fn change_state(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    aegis::check_write(&engine.db, &visit.member).await?;
    let consent = sent_field(&request, "consent") == "true";
    let is_on = sent_field(&request, "enabled") == "on";
    let ((enabled, consent), said) = match request.get_path("change") {
        Some("switch") if is_on => ((Some(true), None), "aegis_enabled_toast"),
        Some("switch") => ((Some(false), None), "aegis_disabled_toast"),
        Some("consent") => ((None, Some(consent)), "aegis_consent_saved"),
        Some("start") => ((Some(true), Some(consent)), "aegis_enabled_toast"),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let asked = Asked::sent(&request);
    let page = asked.address(visit.guild_id());
    let written = match check_action(&request).await {
        Ok(()) => aegis::change_state(&engine, &visit.member, enabled, consent).await,
        Err(why) => Err(why),
    };
    if let Err(why) = written {
        return Ok(refused(&request, why, &page).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(show_page_again(&request, Some(said), &page).await);
    }
    let parts = show(&engine, &visit, request, asked, None).await?;
    Ok(with_failure_message(parts, &text(said)))
}

/// `POST /security/aegis/detections/{detection_id}/{verdict}`: `confirm`, `dismiss`
/// or `unslow`.
pub async fn decide_detection(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let (verdict, said) = match request.get_path("verdict") {
        Some("confirm") => ("confirm", "aegis_decided_confirm"),
        Some("dismiss") => ("dismiss", "aegis_decided_dismiss"),
        Some("unslow") => ("unslow", "aegis_decided_unslow"),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let detection = request.get_path("detection_id").unwrap_or_default();
    let path = format!(
        "/aegis/detections/{}/{verdict}",
        urlencoding::encode(detection)
    );
    let asked = Asked::sent(&request);
    let page = asked.address(visit.guild_id());
    let told = match check_action(&request).await {
        Ok(()) => tell_bot(&visit, &path, &json!({})).await,
        Err(why) => Err(why),
    };
    if let Err(why) = told {
        return Ok(refused(&request, why, &page).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(show_page_again(&request, Some(said), &page).await);
    }
    let parts = show(&engine, &visit, request, asked, None).await?;
    Ok(with_failure_message(parts, &text(said)))
}

/// What AegisAI says of a sentence, under the thresholds of the page.
#[derive(Serialize)]
pub struct Tested {
    points: i64,
    zone: &'static str,
    verdict: String,
    emotion: String,
    emotion_label: String,
    emotion_score: String,
    /// Empty when none is clear enough.
    topics: String,
    is_shared: bool,
    scale: Scale,
}

/// `POST /security/aegis/test`: scores a sentence. Nothing is saved.
pub async fn test_sentence(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let body = json!({ "text": sent_field(&request, "text") });
    let answer = match check_token(&request) {
        Ok(()) => tell_bot(&visit, "/aegis/test", &body).await,
        Err(why) => Err(why),
    };
    let answer = match answer {
        Ok(answer) => answer,
        Err(why) => {
            let page = link_to(visit.guild_id(), PATH);
            return Ok(refused(&request, why, &page).await);
        }
    };
    let threshold = |name, usual| sent_field(&request, name).parse::<i64>().unwrap_or(usual);
    let review = threshold("reviewThreshold", 80);
    let auto = threshold("autoThreshold", 95);
    let tested = Tested::of(&answer, review, auto);
    let asked = Asked {
        sub: Some("settings".to_string()),
        ..Asked::default()
    };
    show(&engine, &visit, request, asked, Some(tested)).await
}

impl Tested {
    fn of(answer: &Value, review: i64, auto: i64) -> Self {
        let score = answer.get("toxicity").and_then(Value::as_f64);
        let points_of = points(score.unwrap_or_default());
        let zone = zone_of(points_of, review, auto);
        let emotion = &answer["emotion"];
        let label = emotion["label"].as_str().unwrap_or_default();
        Self {
            points: points_of,
            zone,
            verdict: text(&format!("aegis_test_result_{zone}")),
            emotion_label: emotion_label(label),
            emotion: label.to_string(),
            emotion_score: emotion["score"]
                .as_f64()
                .map(|score| format!(" · {} %", points(score)))
                .unwrap_or_default(),
            topics: answer["topics"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .map(topic_label)
                .collect::<Vec<_>>()
                .join(", "),
            is_shared: answer.get("saved").and_then(Value::as_bool) == Some(true),
            scale: Scale::of(review, auto).marked(points_of),
        }
    }
}

/// Asks the bot, once what was sent is checked.
async fn tell_bot(visit: &Visit, path: &str, body: &Value) -> Result<Value, Failure> {
    visit
        .send_to_bot(Method::POST, path, body)
        .await
        .map_err(from_bot)
}
