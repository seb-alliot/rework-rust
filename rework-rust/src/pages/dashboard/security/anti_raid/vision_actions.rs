//! What the buttons and the lists of Kotbo Vision write. The bot writes the
//! lists and their images: it keeps them in its memory, to compare each one posted.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    Asked,
    actions::{answer, answer_at, id_in_path, pass_on, sent_field, tell_bot},
    settings::VISION_SANCTIONS,
};
use base_web::{request::InAddress, response::Failure};
use dashboard_frame::visit::{
    member_visit::{OwnVisit, Visit},
    server_choices,
};
use forms_settings_cards::{Kind, Setting, Written};
use guild_raid_protection::content::vision::handling::review_decisions;
use page_settings_cards::read_sent;
use tools::{
    forms::htmx_forms::check_action,
    writing::translated_texts::{text, text_with},
};

const TAB: &str = "vision";
/// The sanctions that last.
const LASTING: [&str; 3] = ["TIMEOUT", "BAN", "JAIL"];
/// A year, the longest the bot keeps one.
const MOST_MINUTES: i64 = 365 * 24 * 60;

fn setting(name: &str, kind: Kind) -> Setting {
    Setting {
        name: name.to_string(),
        kind,
    }
}

/// `POST /security/anti-raid/vision/reviews/{review_id}`: whether an image is one of
/// those refused.
pub async fn judge_image(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let is_confirmed = sent_field(&request, "decision") == "confirm";
    let review_id = request.part("review_id");
    let decided = match check_action(&request).await {
        Ok(()) => review_decisions::decide(&engine, &visit.member, review_id, is_confirmed).await,
        Err(why) => Err(why),
    };
    let done = decided.map(|decided| match (is_confirmed, &decided.sanction) {
        (false, _) => text("vis_image_dismissed"),
        (true, Some(sanction)) => {
            text_with("vis_image_banned_sanctioned", &[("sanction", sanction)])
        }
        (true, None) => text("vis_image_banned"),
    });
    answer(&engine, &visit, request, TAB, done).await
}

/// `POST /security/anti-raid/vision/lists`: a new list, which is then opened.
pub async fn create_list(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let created = match read_sent(&request, [], vec![setting("name", Kind::Text)]).await {
        Ok(list) => {
            let list = Value::Object(list);
            pass_on(&visit, Method::POST, "/vision/lists", &list).await
        }
        Err(why) => Err(why),
    };
    let mut asked = Asked::sent(&request);
    let done = created.map(|answer| {
        let read = |name: &str| answer["list"][name].as_str().unwrap_or_default();
        asked.list = Some(read("id").to_string());
        text_with("vis_list_created", &[("name", read("name"))])
    });
    answer_at(&engine, &visit, request, TAB, asked, done).await
}

/// `POST /security/anti-raid/vision/lists/{list_id}/{change}`: `switch`, `settings`
/// or `remove`.
pub async fn change_list(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let path = format!("/vision/lists/{}", id_in_path(&request, "list_id"));
    let settings = match request.get_path("change") {
        Some("switch") => vec![setting("enabled", Kind::Switch)],
        Some("settings") => settings_of_list(&visit, &request).await,
        Some("remove") => {
            let removed = tell_bot(&visit, &request, Method::DELETE, &path, &json!({})).await;
            let done = removed.map(|_| text("vis_list_deleted"));
            return answer(&engine, &visit, request, TAB, done).await;
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let changed = match read_sent(&request, [], settings).await {
        Ok(list) => {
            let list = Value::Object(list);
            pass_on(&visit, Method::PATCH, &path, &list).await
        }
        Err(why) => Err(why),
    };
    // Its fields show it by themselves.
    let done = changed.map(|_| String::new());
    answer(&engine, &visit, request, TAB, done).await
}

/// The duration isn't changed while the sanction has none.
async fn settings_of_list(visit: &Visit, request: &Page) -> Vec<Setting> {
    let channels = server_choices::text_channels(visit)
        .await
        .unwrap_or_default();
    let channels = channels.into_iter().map(|channel| channel.id).collect();
    let sanctions = VISION_SANCTIONS
        .iter()
        .map(|(value, _)| ToString::to_string(value));
    let sanctions = sanctions.collect();
    let mut settings = vec![
        setting("reviewChannelId", Kind::Choice(channels, Written::OrNull)),
        setting("sanction", Kind::Choice(sanctions, Written::OrNull)),
    ];
    if LASTING.contains(&sent_field(request, "sanction")) {
        let minutes = Kind::Whole {
            min: 0,
            max: MOST_MINUTES,
        };
        settings.push(setting("durationMin", minutes));
    }
    settings
}

/// `POST /security/anti-raid/vision/images/{image_id}/{change}`: `status` or
/// `remove`.
pub async fn change_image(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let path = format!("/vision/images/{}", id_in_path(&request, "image_id"));
    let (method, body) = match request.get_path("change") {
        Some("status") => (
            Method::PATCH,
            json!({ "status": sent_field(&request, "status") }),
        ),
        Some("remove") => (Method::DELETE, json!({})),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let changed = tell_bot(&visit, &request, method, &path, &body).await;
    // The images show it by themselves.
    let done = changed.map(|_| String::new());
    answer(&engine, &visit, request, TAB, done).await
}
