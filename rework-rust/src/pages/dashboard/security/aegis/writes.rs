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
    Answer, Asked, PATH, Scale, emotion_label, points,
    settings::{Settings, load_modules},
    show, zone_of,
};
use crate::{
    bot::presence,
    common::response::Failure,
    formulaires::security::{Kind, Setting},
    guild::automod::aegis,
    pages::dashboard::{
        security::{
            answers::{done, from_bot},
            settings_cards::read_sent,
        },
        shared::{
            htmx_forms::{check_action, check_token, is_from_htmx, refused, saved, saying},
            member_visit::{OwnVisit, Visit},
            page_links::link_to,
            translated_texts::text,
        },
    },
};

fn whole(name: &str, min: i64, max: i64) -> Setting {
    Setting {
        name: name.to_string(),
        kind: Kind::Whole { min, max },
    }
}

/// The thresholds, that the page draws by itself.
fn thresholds() -> Vec<Setting> {
    vec![
        whole("reviewThreshold", 50, 99),
        whole("autoThreshold", 51, 100),
    ]
}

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
    let sent = if asked.sub.as_deref() == Some("modules") {
        let shown = load_modules(&visit, &config).await;
        read_sent(&request, &shown, Vec::new()).await
    } else {
        let shown = Settings::load(&visit, &config).await;
        read_sent(&request, shown.cards(), thresholds()).await
    };
    let written = match sent {
        Ok(sent) => aegis::change(&engine, &visit.member, &sent).await,
        Err(why) => Err(why),
    };
    if let Err(why) = written {
        return Ok(refused(&request, why, &page).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(done(&request, Some("aegis_saved"), &page).await);
    }
    let parts = show(&engine, &visit, request, asked, None).await?;
    Ok(saved(parts))
}

/// `POST /security/aegis/{change}`: `switch` turns it on or off, `consent` says
/// whether the messages may train the model, `start` does both the first time.
pub async fn change_state(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    aegis::check_write(&engine.db, &visit.member).await?;
    let consent = sent(&request, "consent") == "true";
    let is_on = sent(&request, "enabled") == "on";
    let (change, said) = match request.get_path("change") {
        Some("switch") if is_on => (json!({ "enabled": true }), "aegis_enabled_toast"),
        Some("switch") => (json!({ "enabled": false }), "aegis_disabled_toast"),
        Some("consent") => (json!({ "trainingConsent": consent }), "aegis_consent_saved"),
        Some("start") => (
            json!({ "trainingConsent": consent, "enabled": true }),
            "aegis_enabled_toast",
        ),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let asked = Asked::sent(&request);
    let page = asked.address(visit.guild_id());
    let change = change.as_object().cloned().unwrap_or_default();
    let written = match check_action(&request).await {
        Ok(()) => aegis::change(&engine, &visit.member, &change).await,
        Err(why) => Err(why),
    };
    if let Err(why) = written {
        return Ok(refused(&request, why, &page).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(done(&request, Some(said), &page).await);
    }
    let parts = show(&engine, &visit, request, asked, None).await?;
    Ok(saying(parts, &text(said)))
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
        return Ok(done(&request, Some(said), &page).await);
    }
    let parts = show(&engine, &visit, request, asked, None).await?;
    Ok(saying(parts, &text(said)))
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
    is_shared: bool,
    scale: Scale,
}

/// `POST /security/aegis/test`: scores a sentence. Nothing is saved.
pub async fn test_sentence(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let body = json!({ "text": sent(&request, "text") });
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
    let threshold = |name, usual| sent(&request, name).parse::<i64>().unwrap_or(usual);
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

pub(super) fn sent<'a>(request: &'a Page, name: &str) -> &'a str {
    request
        .prisme
        .checked_data()
        .and_then(|sent| sent.get(name))
        .map_or("", String::as_str)
}
