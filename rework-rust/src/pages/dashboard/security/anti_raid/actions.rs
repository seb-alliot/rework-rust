//! What the buttons of the anti-raid do at once. The bot does nearly all of it:
//! it locks the server, posts its messages and keeps the images in its memory.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    success,
};

use super::{Asked, Saved, shield::switched, show};
use crate::{
    common::response::Failure,
    formulaires::security::ShieldPanel,
    guild::raid_protection::reports,
    pages::dashboard::{
        security::{answers::from_bot, settings_cards::written},
        shared::{
            htmx_forms::{
                check_action, check_token, is_from_htmx, moved_to, refused, saying, why_refused,
            },
            member_visit::{OwnVisit, Visit},
            translated_texts::{text, text_with},
        },
    },
};

/// `POST /security/anti-raid/shield/level`
pub async fn set_shield_level(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let level = sent(&request, "level").to_string();
    let body = json!({ "level": level.parse::<i64>().unwrap_or_default() });
    let answered = tell_bot(&visit, &request, Method::POST, "/shield", &body).await;
    let done = answered.map(|answer| {
        let with_level = |name: &str| text_with(name, &[("level", &level)]);
        let warnings = answer.get("warnings").and_then(Value::as_array);
        let warnings: Vec<&str> = warnings
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        if warnings.is_empty() {
            with_level("shc_level_applied")
        } else {
            let partly = with_level("shc_level_applied_partial");
            format!("{partly}\n{}", warnings.join(","))
        }
    });
    answer(&engine, &visit, request, "detection", done).await
}

/// `POST /security/anti-raid/shield/panel`: in the channel picked, or in a new one
/// with `create`.
pub async fn publish_shield_panel(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done = publish(&visit, &request).await;
    answer(&engine, &visit, request, "detection", done).await
}

async fn publish(visit: &Visit, request: &Page) -> Result<String, Failure> {
    let (body, said) = if sent(request, "create").is_empty() {
        let form = request.form::<ShieldPanel>(ShieldPanel::NAME);
        let form = match ValidationForm::try_form(form, request).await {
            Ok(form) => form,
            Err(form) => return Err(why_refused(form.forms())),
        };
        let channel = form.cleaned::<String>("shield_panel_channel_id");
        (json!({ "channelId": channel }), "slp_published")
    } else {
        // The button of the same form, whose channel is then left empty.
        check_token(request)?;
        (json!({ "create": true }), "shc_channel_created_published")
    };
    pass_on(visit, Method::POST, "/shield/panel", &body).await?;
    Ok(text(said))
}

/// `POST /security/anti-raid/shield/status`: the channel that shows the level.
pub async fn create_shield_status(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let answered = tell_bot(&visit, &request, Method::POST, "/shield/status", &json!({})).await;
    let done = answered.map(|_| text("shc_status_channel_created"));
    answer(&engine, &visit, request, "detection", done).await
}

/// `POST /security/anti-raid/emergency/{control}`: turns one of the switches of
/// emergency on or off.
pub async fn switch_emergency(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let control = request.get_path("control").unwrap_or_default();
    let is_on = sent(&request, "active") == "true";
    let Some(said) = switched(control, is_on) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let path = format!("/{control}");
    let body = json!({ "active": is_on });
    let answered = tell_bot(&visit, &request, Method::POST, &path, &body).await;
    let done = answered.map(|_| said);
    answer(&engine, &visit, request, "detection", done).await
}

/// `POST /security/anti-raid/jail/provision`: makes the role of the jail and its
/// channel, or puts them right.
pub async fn provision_jail(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let done = provision(&visit, &request).await;
    answer(&engine, &visit, request, "jail", done).await
}

async fn provision(visit: &Visit, request: &Page) -> Result<String, Failure> {
    let Some(settings) = Saved::read(visit).await else {
        let why = text("arx_config_unavailable");
        return Err(Failure::refused(StatusCode::BAD_GATEWAY, &why));
    };
    let is_missing = written(&settings.answer.config, "jailChannelId").is_empty();
    let body = json!({ "createChannel": is_missing });
    let answer = tell_bot(visit, request, Method::POST, "/jail/provision", &body).await?;
    let count = count_in(&answer, "channelsUpdated");
    Ok(text_with("ar_jail_role_ready", &[("count", &count)]))
}

/// `POST /security/anti-raid/reports/{report_id}`
pub async fn decide_report(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    reports::check_write(&engine.db, &visit.member).await?;
    let is_resolved = sent(&request, "resolved") == "true";
    let report_id = request.get_path("report_id").unwrap_or_default();
    let decided = match check_action(&request).await {
        Ok(()) => reports::decide(&engine, &visit.member, report_id, is_resolved).await,
        Err(why) => Err(why),
    };
    let said = if is_resolved {
        "ar_report_resolved"
    } else {
        "ar_report_rejected"
    };
    let done = decided.map(|()| text(said));
    answer(&engine, &visit, request, "queues", done).await
}

/// `POST /security/anti-raid/invite-requests/{request_id}`: the bot makes the
/// invite and tells the member.
pub async fn decide_invite(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let is_approved = sent(&request, "approved") == "true";
    let path = format!(
        "/invite-requests/{}/decision",
        id_in_path(&request, "request_id")
    );
    let body = json!({ "approved": is_approved });
    let answered = tell_bot(&visit, &request, Method::POST, &path, &body).await;
    let said = if is_approved {
        "ar_invite_approved"
    } else {
        "ar_request_rejected"
    };
    let done = answered.map(|_| text(said));
    answer(&engine, &visit, request, "queues", done).await
}

/// `POST /security/anti-raid/lineage/{user_id}/quarantine`: those a member invited,
/// counted first, then touched with `apply`.
pub async fn quarantine(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let is_applied = sent(&request, "apply") == "true";
    let path = format!("/lineage/{}/quarantine", id_in_path(&request, "user_id"));
    let body = json!({ "dryRun": !is_applied });
    let answered = tell_bot(&visit, &request, Method::POST, &path, &body).await;
    let result = match answered {
        Ok(mut answer) => answer["result"].take(),
        Err(why) => return answer(&engine, &visit, request, "queues", Err(why)).await,
    };
    if is_applied {
        let applied = count_in(&result, "applied");
        let skipped = count_in(&result, "skipped");
        let counts = [("applied", applied.as_str()), ("skipped", &skipped)];
        let said = text_with("ar_quarantine_applied", &counts);
        return answer(&engine, &visit, request, "queues", Ok(said)).await;
    }
    let touched = result.get("targets").and_then(Value::as_array);
    let touched = Some(touched.map_or(0, Vec::len));
    let asked = Asked::sent(&request);
    show(&engine, &visit, request, "queues", asked, touched).await
}

/// Has the bot do what a button of `raid-actions` asks, at `path` of its anti-raid.
pub(super) async fn tell_bot(
    visit: &Visit,
    request: &Page,
    method: Method,
    path: &str,
    body: &Value,
) -> Result<Value, Failure> {
    check_action(request).await?;
    pass_on(visit, method, path, body).await
}

/// The same for what another form sent, once it is checked.
pub(super) async fn pass_on(
    visit: &Visit,
    method: Method,
    path: &str,
    body: &Value,
) -> Result<Value, Failure> {
    visit
        .send_to_bot(method, &format!("/raid-protection{path}"), body)
        .await
        .map_err(from_bot)
}

/// What a button or a field of the page sent under `name`, or nothing.
pub(super) fn sent<'a>(request: &'a Page, name: &str) -> &'a str {
    request
        .prisme
        .checked_data()
        .and_then(|sent| sent.get(name))
        .map_or("", String::as_str)
}

/// The identifier `name` of the address, for the address of the bot.
pub(super) fn id_in_path(request: &Page, name: &str) -> String {
    urlencoding::encode(request.get_path(name).unwrap_or_default()).into_owned()
}

fn count_in(answer: &Value, name: &str) -> String {
    let count = answer.get(name).and_then(Value::as_i64);
    count.unwrap_or_default().to_string()
}

/// The page once a button of `tab` did what it had to, with what there is to say, if
/// anything.
pub(super) async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: &'static str,
    done: Result<String, Failure>,
) -> Result<Response, Failure> {
    let asked = Asked::sent(&request);
    answer_at(engine, visit, request, tab, asked, done).await
}

/// The same for a button that opens something else of the tab.
pub(super) async fn answer_at(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    tab: &'static str,
    asked: Asked,
    done: Result<String, Failure>,
) -> Result<Response, Failure> {
    let page = asked.address(visit.guild_id(), tab);
    let said = match done {
        Ok(said) => said,
        Err(why) => return Ok(refused(&request, why, &page).await),
    };
    if !is_from_htmx(&request.headers) {
        if !said.is_empty() {
            success!(request.notices => said);
        }
        return Ok(Redirect::to(&page).into_response());
    }
    // The first tab is also at the address of the page itself.
    let is_first = tab == "detection";
    let parts = show(engine, visit, request, tab, asked, None).await?;
    let parts = if is_first {
        parts
    } else {
        moved_to(parts, &page)
    };
    Ok(if said.is_empty() {
        parts
    } else {
        saying(parts, &said)
    })
}
