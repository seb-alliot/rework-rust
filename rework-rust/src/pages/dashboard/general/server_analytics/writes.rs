//! What the page changes: its saved views, the notes on the curves, the alerts and the
//! scheduled reports, the emojis refused and the settings of the silent members. The bot
//! turns on the statistics of the words, counts the members again, sends a report as a
//! test and kicks the silent ones.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, from_str, json},
        *,
    },
    translation::t,
};

use super::{PATH, show};
use crate::{
    common::{request::JsonBody, response::Failure},
    formulaires::{
        analytics::{
            AlertDialog, ChartNote, ReportDialog, SavedView, SilentMembersCleanup,
            SilentMembersSettings,
        },
        automod::{EmojiBan, Picked},
        shared::settings_parts::written,
    },
    guild::{
        access::Own,
        analytics::{alerts, annotations, report_schedules, saved_views},
        automod::emoji_bans,
        members::ghost_members,
    },
    pages::dashboard::{
        communication::answers::{ask_bot, written_by},
        shared::{
            htmx_forms::{
                check_action, is_from_htmx, refused, saying, saying_failed, saying_partly,
                why_refused,
            },
            member_visit::{OwnVisit, Visit},
            opened_page::OpenedPage,
            route_answers::path_with,
            translated_texts::{text, text_with},
        },
    },
};

/// What the address calls a rule or a report that isn't written yet.
const NEW: &str = "new";

/// What to say of a change, and how it went.
enum Said {
    Done(String),
    Partly(String),
    Failed(String),
    /// The page shows it.
    Nothing,
}

impl Said {
    fn done(key: &str) -> Self {
        Self::Done(text(key))
    }
}

/// `{id}`, or another part of the address.
fn named<'a>(request: &'a Page, name: &str) -> &'a str {
    request.get_path(name).unwrap_or_default()
}

fn own(visit: &Visit) -> Own {
    Own(visit.member.clone())
}

/// `POST /analytics/views/save`
pub async fn save_view(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<SavedView>(SavedView::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let form = form.into_form();
            let view = json!({
                "name": form.cleaned::<String>("name"),
                "payload": form.cleaned::<Value>("payload"),
                "shared": form.cleaned::<bool>("shared"),
            });
            written_by(saved_views::save(
                visit.engine(),
                own(&visit),
                JsonBody(view),
            ))
            .await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let written = written.map(|_| Said::done("anx_views_saved"));
    answer(&engine, &visit, request, written).await
}

/// `POST /analytics/views/{id}/delete`
pub async fn delete_view(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match check_action(&request).await {
        Ok(()) => {
            let view = path_with("id", named(&request, "id"))?;
            written_by(saved_views::remove(visit.engine(), own(&visit), view)).await
        }
        Err(failure) => Err(failure),
    };
    answer(&engine, &visit, request, written.map(|_| Said::Nothing)).await
}

/// `POST /analytics/notes/add`
pub async fn add_note(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<ChartNote>(ChartNote::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let form = form.into_form();
            let note = json!({
                "dateKey": written(form.forms(), "date_key"),
                "label": written(form.forms(), "label"),
            });
            written_by(annotations::add(
                visit.engine(),
                own(&visit),
                JsonBody(note),
            ))
            .await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    answer(&engine, &visit, request, written.map(|_| Said::Nothing)).await
}

/// `POST /analytics/notes/{id}/delete`
pub async fn delete_note(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match check_action(&request).await {
        Ok(()) => {
            let note = path_with("id", named(&request, "id"))?;
            written_by(annotations::remove(visit.engine(), own(&visit), note)).await
        }
        Err(failure) => Err(failure),
    };
    answer(&engine, &visit, request, written.map(|_| Said::Nothing)).await
}

/// `POST /analytics/alerts/save/{id}`, `new` for one that isn't written yet.
pub async fn save_alert(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<AlertDialog>(AlertDialog::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let rule = form.into_form().sent();
            write_alert(&visit, named(&request, "id"), rule).await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let written = written.map(|_| Said::done("anx_alert_saved"));
    answer(&engine, &visit, request, written).await
}

async fn write_alert(visit: &Visit, id: &str, rule: Value) -> Result<Value, Failure> {
    let (engine, member, rule) = (visit.engine(), own(visit), JsonBody(rule));
    if id == NEW {
        return written_by(alerts::add(engine, member, rule)).await;
    }
    let id = path_with("id", id)?;
    written_by(alerts::change(engine, member, id, rule)).await
}

/// `POST /analytics/alerts/{id}/{deed}`
pub async fn act_on_alert(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = named(&request, "id");
    let deed = named(&request, "deed");
    if !["enable", "disable", "delete"].contains(&deed) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let written = match check_action(&request).await {
        Ok(()) if deed == "delete" => {
            let rule = path_with("id", id)?;
            written_by(alerts::remove(visit.engine(), own(&visit), rule)).await
        }
        Ok(()) => {
            let read = alerts::read(visit.engine(), visit.member.clone());
            let known = written_by(read).await;
            let is_on = deed == "enable";
            match known.and_then(|known| {
                switched(&known["rules"], id, is_on, "api.analytics_alert_not_found")
            }) {
                Ok(rule) => write_alert(&visit, id, rule).await,
                Err(failure) => Err(failure),
            }
        }
        Err(failure) => Err(failure),
    };
    answer(&engine, &visit, request, written.map(|_| Said::Nothing)).await
}

/// The one of `known` whose id is `id`, on or off: its route takes the whole of it.
/// `missing`: what to say of one that is gone.
fn switched(known: &Value, id: &str, is_on: bool, missing: &str) -> Result<Value, Failure> {
    let known = known.as_array().map(Vec::as_slice).unwrap_or_default();
    let Some(one) = known.iter().find(|one| one["id"] == id) else {
        return Err(Failure::refused(StatusCode::NOT_FOUND, &t(missing)));
    };
    let mut one = one.clone();
    one["enabled"] = json!(is_on);
    Ok(one)
}

/// `POST /analytics/reports/save/{id}`, `new` for one that isn't written yet.
pub async fn save_report(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<ReportDialog>(ReportDialog::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let schedule = form.into_form().sent();
            write_report(&visit, named(&request, "id"), schedule).await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let written = written.map(|_| Said::done("anx_rep_saved"));
    answer(&engine, &visit, request, written).await
}

async fn write_report(visit: &Visit, id: &str, schedule: Value) -> Result<Value, Failure> {
    let (engine, member, schedule) = (visit.engine(), own(visit), JsonBody(schedule));
    if id == NEW {
        return written_by(report_schedules::add(engine, member, schedule)).await;
    }
    let id = path_with("id", id)?;
    written_by(report_schedules::change(engine, member, id, schedule)).await
}

/// `POST /analytics/reports/{id}/{deed}`
pub async fn act_on_report(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = named(&request, "id");
    let deed = named(&request, "deed");
    if !["enable", "disable", "delete", "test"].contains(&deed) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let written = match check_action(&request).await {
        Ok(()) if deed == "test" => {
            let path = format!("/analytics/reports/{}/test", urlencoding::encode(id));
            ask_bot(&visit, Method::POST, &path, &json!({})).await
        }
        Ok(()) if deed == "delete" => {
            let schedule = path_with("id", id)?;
            written_by(report_schedules::remove(
                visit.engine(),
                own(&visit),
                schedule,
            ))
            .await
        }
        Ok(()) => {
            let read = report_schedules::read(visit.engine(), visit.member.clone());
            let known = written_by(read).await;
            let is_on = deed == "enable";
            match known.and_then(|known| {
                switched(
                    &known["schedules"],
                    id,
                    is_on,
                    "api.analytics_report_not_found",
                )
            }) {
                Ok(schedule) => write_report(&visit, id, schedule).await,
                Err(failure) => Err(failure),
            }
        }
        Err(failure) => Err(failure),
    };
    let said = if deed == "test" {
        Said::done("anx_rep_test_sent")
    } else {
        Said::Nothing
    };
    answer(&engine, &visit, request, written.map(|_| said)).await
}

/// `POST /analytics/words/enable`
pub async fn enable_words(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match check_action(&request).await {
        Ok(()) => {
            let sent = json!({ "wordStatsEnabled": true });
            ask_bot(&visit, Method::PATCH, "/channels-management", &sent).await
        }
        Err(failure) => Err(failure),
    };
    let written = written.map(|_| Said::done("an_adv_words_enabled_toast"));
    answer(&engine, &visit, request, written).await
}

/// `POST /analytics/members/rescan`
pub async fn count_members_again(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match check_action(&request).await {
        Ok(()) => {
            let sent = json!({ "force": false });
            ask_bot(&visit, Method::POST, "/analytics/rescan-members", &sent).await
        }
        Err(failure) => Err(failure),
    };
    let written = written.map(|_| Said::done("an_mem_sync_started"));
    answer(&engine, &visit, request, written).await
}

/// `POST /analytics/emoji-bans/add`: an emoji or a sticker of the rankings, deleted from
/// now on.
pub async fn ban_emoji(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<EmojiBan>(EmojiBan::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let form = form.into_form();
            match from_str::<Picked>(written(form.forms(), EmojiBan::PICKED)) {
                Ok(picked) => {
                    let rule = json!({
                        "kind": picked.kind,
                        "key": picked.key,
                        "name": picked.name,
                        "iconUrl": picked.icon_url,
                        "action": "DELETE",
                    });
                    written_by(emoji_bans::add(visit.engine(), own(&visit), JsonBody(rule))).await
                }
                Err(_) => return Ok(StatusCode::BAD_REQUEST.into_response()),
            }
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    answer(&engine, &visit, request, written.map(|_| Said::Nothing)).await
}

/// `POST /analytics/emoji-bans/{id}/delete`
pub async fn allow_emoji(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match check_action(&request).await {
        Ok(()) => {
            let rule = path_with("id", named(&request, "id"))?;
            written_by(emoji_bans::remove(visit.engine(), own(&visit), rule)).await
        }
        Err(failure) => Err(failure),
    };
    answer(&engine, &visit, request, written.map(|_| Said::Nothing)).await
}

/// `POST /analytics/ghosts/save`
pub async fn save_silent_members(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<SilentMembersSettings>(SilentMembersSettings::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let sent = JsonBody(form.into_form().sent());
            written_by(ghost_members::configure(visit.engine(), own(&visit), sent)).await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let written = written.map(|_| Said::done("ghost_saved"));
    answer(&engine, &visit, request, written).await
}

/// `POST /analytics/ghosts/recompute`
pub async fn recompute_silent_members(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match check_action(&request).await {
        Ok(()) => written_by(ghost_members::recompute(visit.engine(), own(&visit))).await,
        Err(failure) => Err(failure),
    };
    let written = written.map(|answer| {
        let counts = answer["counts"].as_object();
        let members: i64 = counts
            .into_iter()
            .flat_map(|counts| counts.values())
            .filter_map(Value::as_i64)
            .fold(0, |sum, count| sum + count);
        let members = members.to_string();
        Said::Done(text_with("ghost_recompute_done", &[("n", &members)]))
    });
    answer(&engine, &visit, request, written).await
}

/// `POST /analytics/ghosts/prune`: those of the preview, whose number was written.
pub async fn remove_silent_members(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<SilentMembersCleanup>(SilentMembersCleanup::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let sent = form.into_form().sent();
            ask_bot(&visit, Method::POST, "/ghost-members/prune", &sent).await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let written = written.map(|answer| {
        let count = |name: &str| answer[name].as_i64().unwrap_or_default().to_string();
        let (done, failed) = (count("successCount"), count("failureCount"));
        match answer["status"].as_str() {
            Some("COMPLETED") => Said::Done(text_with("ghost_prune_done", &[("n", &done)])),
            Some("PARTIAL") => {
                let values = [("n", done.as_str()), ("f", failed.as_str())];
                Said::Partly(text_with("ghost_prune_partial", &values))
            }
            _ => Said::Failed(text("ghost_prune_failed")),
        }
    });
    answer(&engine, &visit, request, written).await
}

/// The view it was asked from once written, which says it; or why it was refused.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Said, Failure>,
) -> Result<Response, Failure> {
    let opened = OpenedPage::of(visit, &request, PATH);
    let said = match written {
        Ok(said) => said,
        Err(failure) => return Ok(refused(&request, failure, &opened.address()).await),
    };
    if !is_from_htmx(&request.headers) {
        let said = match &said {
            Said::Done(said) | Said::Partly(said) | Said::Failed(said) => said,
            Said::Nothing => "",
        };
        return Ok(opened.again(&request, said).await);
    }
    let page = show(engine, visit, request, &opened.tab, &opened.address()).await?;
    Ok(match said {
        Said::Done(said) => saying(page, &said),
        Said::Partly(said) => saying_partly(page, &said),
        Said::Failed(said) => saying_failed(page, &said),
        Said::Nothing => page,
    })
}
