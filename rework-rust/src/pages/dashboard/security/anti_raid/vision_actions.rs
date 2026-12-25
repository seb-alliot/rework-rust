//! What the buttons and the lists of Kotbo Vision write. The bot does it all: it
//! keeps the images refused in its memory, to compare each one posted.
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
use base::common::web::response::Failure;
use dashboard_frame::visit::{
    member_visit::{OwnVisit, Visit},
    server_choices,
};
use forms_settings_cards::{Kind, Setting, Written};
use page_settings_cards::read_sent;
use tools::writing::translated_texts::{text, text_with};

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
    let path = format!("/vision/reviews/{}", id_in_path(&request, "review_id"));
    let body = json!({ "decision": if is_confirmed { "confirm" } else { "dismiss" } });
    let answered = tell_bot(&visit, &request, Method::POST, &path, &body).await;
    let done = answered.map(|answer| {
        let sanction = answer.get("sanction").and_then(Value::as_str);
        match (is_confirmed, sanction) {
            (false, _) => text("vis_image_dismissed"),
            (true, Some(sanction)) if !sanction.is_empty() => {
                text_with("vis_image_banned_sanctioned", &[("sanction", sanction)])
            }
            (true, _) => text("vis_image_banned"),
        }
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
