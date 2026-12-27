//! The window that makes a transcript of the logs, and its form.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
};

use super::{
    PATH,
    desk::Desk,
    server_names::ServerNames,
    show_part,
    viewer::ShownTranscript,
    writes::{created_id, failed},
};
use base_web::response::Failure;
use base_writing::format::{is_discord_id, iso_date};
use dashboard_frame::visit::member_visit::{OwnVisit, Visit};
use tools::{
    forms::{
        form_choices::Choice,
        htmx_forms::{check_token, is_from_htmx, refused, saved_form, sent_field},
    },
    page::page_links::link_to,
};

/// What the page that opens the window proposes, in its address.
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Proposed {
    title: String,
    /// Instants, as `2026-12-21T18:30:00Z`.
    from: String,
    to: String,
    channel_id: String,
    member_id: String,
    member_name: String,
}

/// As `transcript_creation` takes it.
#[derive(Serialize)]
struct Creation {
    address: String,
    title: String,
    from: String,
    to: String,
    channels: Vec<Choice>,
    channel: Option<String>,
    member: Option<Choice>,
}

/// `GET /logs/transcripts/new`
pub async fn creation_window(visit: Visit, request: Page) -> Result<Response, Failure> {
    let address = link_to(visit.guild_id(), PATH);
    if !is_from_htmx(&request.headers) {
        return Ok(Redirect::to(&address).into_response());
    }
    let proposed: Proposed = request.query().unwrap_or_default();
    let names = ServerNames::ask(visit.guild_id()).await;
    let creation = Creation {
        address,
        title: proposed.title,
        from: instant(&proposed.from),
        to: instant(&proposed.to),
        channels: names.channels,
        channel: Some(proposed.channel_id).filter(|id| is_discord_id(id)),
        member: member(proposed.member_id, proposed.member_name),
    };
    Ok(show_part(request, "creation", creation))
}

/// Empty for what isn't one: the window then proposes the last 24 hours.
fn instant(written: &str) -> String {
    written
        .parse::<DateTime<Utc>>()
        .map_or_else(|_| String::new(), |at| iso_date(&at.naive_utc()))
}

fn member(id: String, name: String) -> Option<Choice> {
    if !is_discord_id(&id) {
        return None;
    }
    let name = if name.is_empty() { id.clone() } else { name };
    Some(Choice { id, name })
}

/// `POST /logs/transcripts`: answers with the transcript made.
pub async fn create(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let desk = Desk::open(&engine, &visit).await?;
    let body = asked_transcript(&request, &desk);
    let made = visit
        .send_to_bot(Method::POST, "/transcripts/from-logs", &body)
        .await;
    match made.and_then(|answer| created_id(&answer)) {
        Ok(id) => {
            let transcript = ShownTranscript::ask(&desk, &id).await;
            Ok(saved_form(show_part(request, "viewer", transcript)))
        }
        Err(refusal) => {
            let back = link_to(visit.guild_id(), PATH);
            Ok(refused(&request, failed(refusal), &back).await)
        }
    }
}

fn asked_transcript(request: &Page, desk: &Desk<'_>) -> Value {
    let sent = |name: &str| sent_field(request, name).trim();
    let listed = |name: &str| -> Vec<&str> {
        let values = sent(name).split(',').map(str::trim);
        values.filter(|value| !value.is_empty()).collect()
    };
    let instant = |name: &str| desk.instant(sent(name), sent("zone")).unwrap_or_default();
    let mut filters = Map::new();
    for (field, key) in [("channel", "channelId"), ("member", "memberId")] {
        if !sent(field).is_empty() {
            filters.insert(key.to_string(), sent(field).into());
        }
    }
    let types = listed("event_types");
    if !types.is_empty() {
        filters.insert("eventTypes".to_string(), json!(types));
    }
    let mut body = json!({
        "sources": listed("sources"),
        "from": instant("from"),
        "to": instant("to"),
        "filters": filters,
        "includeDeleted": !sent("include_deleted").is_empty(),
    });
    if !sent("title").is_empty() {
        body["title"] = sent("title").into();
    }
    body
}
