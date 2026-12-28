//! What `/admin/wrapped` changes for a server: its lock, what was made of it, and the
//! message that announces it, which the bot sends.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{PATH, announcement::Badge, wrapped};
use administration_frame::{
    visit::Visit,
    writes::{Written, answer_of_route, done_by, drawn_again, same_in_address, why_of},
};
use administration_servers::wrapped as rules;
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::economy::page_writes::sent_form_values;
use form_shared::settings_parts::field_text;
use forms_administration::{WrappedAnnouncement, WrappedLock};
use tools::{
    answers::route_answers::path_with,
    forms::htmx_forms::{accepted, is_from_htmx, telling_script},
    writing::translated_texts::{number, text, text_with},
};

const API: &str = "/api/admin/wrapped-announce";

/// `POST /admin/wrapped/{guild_id}/lock`: each button sends its own `open`.
pub async fn lock(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let form = accepted::<WrappedLock>(&request, WrappedLock::NAME).await?;
        let (open, said) = match field_text(form.forms(), "open") {
            "true" => (Some(true), "wr_admin_lock_open"),
            "false" => (Some(false), "wr_admin_lock_closed"),
            _ => (None, "wr_admin_lock_reset"),
        };
        let server = same_in_address(&request, "guild_id")?;
        let body = JsonBody(json!({ "open": open }));
        answer_of_route(rules::lock(visit.engine(), visit.admin(), server, body)).await?;
        Ok(text(said))
    }
    .await;
    shown_again(visit, &request, written).await
}

/// `POST /admin/wrapped/{guild_id}/purge`
pub async fn purge(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let server = same_in_address(&request, "guild_id")?;
        let route = rules::purge(visit.engine(), visit.admin(), server);
        let answer = done_by(&request, route).await?;
        let count = count_in(&answer, "deleted");
        Ok(text_with("wr_admin_purged", &[("n", &count)]))
    }
    .await;
    shown_again(visit, &request, written).await
}

/// What became of the announcement, which `wrapped.js` says and writes in its journal.
struct Outcome {
    said: String,
    is_done: bool,
}

/// `POST /admin/wrapped/announce/{step}`: `test`, `send`, `run` or `clear`.
pub async fn announce(visit: Visit, request: Page) -> Response {
    let step = request.get_path("step").unwrap_or_default();
    let name = match step {
        "test" => "cns_wrp_did_test",
        "send" => "cns_wrp_did_send",
        "run" => "cns_wrp_did_run",
        "clear" => "cns_wrp_did_clear",
        _ => return StatusCode::NOT_FOUND.into_response(),
    };
    let outcome = outcome_of(step, &visit, &request).await;
    if !is_from_htmx(&request.headers) {
        return Redirect::to(PATH).into_response();
    }
    let what = text(name);
    let in_journal = |how: &str| text_with("cns_wrp_did", &[("what", &what), ("how", how)]);
    let told = match outcome {
        Ok(Outcome { said, is_done }) => {
            let line = in_journal(&said);
            json!({ "line": line, "said": line, "isDone": is_done })
        }
        Err(failure) => {
            let why = why_of(&failure);
            json!({ "line": in_journal(&why), "said": why, "isDone": false })
        }
    };
    let page = Box::pin(wrapped(visit.asked(), visit)).await;
    telling_script(page, None, "kotbo:announced", &told)
}

async fn outcome_of(step: &str, visit: &Visit, request: &Page) -> Result<Outcome, Failure> {
    let sent = sent_form_values::<WrappedAnnouncement>(request).await?;
    let (server, channel) = (&sent["guild"], &sent["channelId"]);
    if step == "clear" {
        let server = path_with("guild_id", server.as_str().unwrap_or_default())?;
        let route = rules::announcement::forget(visit.engine(), visit.admin(), server);
        let answer = answer_of_route(route).await?;
        let count = count_in(&answer, "deleted");
        return Ok(Outcome {
            said: text_with("cns_wrp_entries", &[("n", &count)]),
            is_done: true,
        });
    }
    let body = match step {
        "test" => json!({ "guildId": server, "channelId": channel }),
        "send" => json!({ "guildId": server }),
        _ => json!({}),
    };
    let path = format!("{API}/{step}");
    let answer = visit.send_to_bot(Method::POST, &path, &body).await?;
    Ok(if step == "run" {
        summed(&answer["summary"])
    } else {
        described(&answer["outcome"], step == "send")
    })
}

/// What the bot did to one server. `counts_already`: announced before is as good.
fn described(outcome: &Value, counts_already: bool) -> Outcome {
    let status = outcome["status"].as_str().unwrap_or_default();
    let badge = Badge::of(status);
    let reason = outcome["reason"].as_str().filter(|why| !why.is_empty());
    Outcome {
        said: match reason {
            Some(why) => badge.because(why).label,
            None => badge.label,
        },
        is_done: status == "SENT" || (counts_already && status == "ALREADY"),
    }
}

fn summed(summary: &Value) -> Outcome {
    let is_due = summary["due"].as_bool().unwrap_or_default();
    let counts = ["processed", "sent", "failed", "skipped", "remaining"];
    let counts = counts.map(|name| (name, count_in(summary, name)));
    let counts = counts
        .each_ref()
        .map(|(name, count)| (*name, count.as_str()));
    Outcome {
        said: text_with(
            if is_due {
                "adm_announce_summary"
            } else {
                "adm_announce_outside_window"
            },
            &counts,
        ),
        is_done: summary["failed"].as_i64() == Some(0),
    }
}

fn count_in(answer: &Value, name: &str) -> String {
    number(answer[name].as_i64().unwrap_or_default())
}

async fn shown_again(visit: Visit, request: &Page, written: Written) -> Response {
    let draw = |visit: Visit| wrapped(visit.asked(), visit);
    drawn_again(visit, request, PATH, written, draw).await
}
