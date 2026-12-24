//! What the page changes: the settings, and what a detection was worth.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{Content, HIGHEST_THRESHOLD, TAB, is_pending_only, settings_parts::THRESHOLDS, show};
use base::common::web::response::Failure;
use formulaires::security::{Kind, Setting};
use guild_raid_protection::spam::spam_settings;
use page_settings_cards::read_sent;
use pages_core::dashboard::{
    security::{
        answers::{from_bot, show_page_again},
        filter_tabs::filter_page,
    },
    shared::{
        forms::htmx_forms::{
            check_action, is_from_htmx, refused, saved_form, with_failure_message,
        },
        page::member_visit::{OwnVisit, Visit},
        writing::translated_texts::text,
    },
};

/// `POST /security/filters/behavioral`
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    spam_settings::check_write(&engine.db, &visit.member).await?;
    let page = filter_page(visit.guild_id(), TAB);
    let written = store_settings(&engine, &visit, &request).await;
    if let Err(why) = written {
        return Ok(refused(&request, why, &page).await);
    }
    if is_from_htmx(&request.headers) {
        let pending_only = is_pending_only(&request);
        let parts = show(&engine, &visit, request, pending_only).await?;
        return Ok(saved_form(parts));
    }
    Ok(show_page_again(&request, Some("ba_config_saved"), &page).await)
}

async fn store_settings(engine: &AEngine, visit: &Visit, request: &Page) -> Result<(), Failure> {
    // Any day will do: only the settings are read there.
    let Some(content) = Content::of(visit, true, false).await else {
        let why = text("asp_config_unavailable");
        return Err(Failure::refused(StatusCode::BAD_GATEWAY, &why));
    };
    let sliders = THRESHOLDS.map(|(name, ..)| Setting {
        name: name.to_string(),
        kind: Kind::Whole {
            min: 0,
            max: HIGHEST_THRESHOLD,
        },
    });
    let cards = [&content.activation, &content.signals, &content.exemptions];
    let sent = read_sent(request, cards, sliders.into()).await?;
    spam_settings::change(engine, &visit.member, &sent).await
}

/// `POST /security/filters/behavioral/detections/{sample_id}`: spam or not. The
/// bot weighs its signals again, which it keeps in its memory.
pub async fn judge_detection(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    spam_settings::check_write(&engine.db, &visit.member).await?;
    let page = filter_page(visit.guild_id(), TAB);
    let sent = request.prisme.checked_data();
    let is_spam = sent.is_some_and(|sent| sent.get("is_spam").is_some_and(|is| is == "true"));
    let sample = request.get_path("sample_id").unwrap_or_default();
    let path = format!(
        "/raid-protection/spam/samples/{}/decision",
        urlencoding::encode(sample)
    );
    let judged = match check_action(&request).await {
        Ok(()) => visit
            .send_to_bot(Method::POST, &path, &json!({ "truePositive": is_spam }))
            .await
            .map_err(from_bot),
        Err(why) => Err(why),
    };
    if let Err(why) = judged {
        return Ok(refused(&request, why, &page).await);
    }
    let said = if is_spam {
        "asp_marked_true_positive"
    } else {
        "asp_marked_false_positive"
    };
    if is_from_htmx(&request.headers) {
        let pending_only = is_pending_only(&request);
        let parts = show(&engine, &visit, request, pending_only).await?;
        return Ok(with_failure_message(parts, &text(said)));
    }
    Ok(show_page_again(&request, Some(said), &page).await)
}
