//! What the page changes on the server: the looks of the member, how they hear of a
//! family of news, their widget and its token.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{PATH, WIDGET, preferences::FamilyRow, show};
use base_auth::signed_in::SignedIn;
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    communication::answers::written_by,
    visit::{
        member_visit::{OwnVisit, render_page},
        opened_page::OpenedPage,
    },
};
use forms_notification_preference::NotificationPreference;
use guild_core::{access::Own, features::sections::admins_only};
use guild_preferences::{
    self as preferences,
    formulaires::DashboardLooks,
    widget::{self, pushing},
};
use member_notifications as notifications;
use tools::{
    forms::htmx_forms::{
        accepted, check_action, is_from_htmx, refused, saying_failed, saying_partly, why_refused,
        with_failure_message,
    },
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

const FAMILY: &str = "pages/dashboard/general/_notification_family.html";

/// `POST /userSettings/looks/save`: the page shows them already.
pub async fn save_looks(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let written = async {
        let form = accepted::<DashboardLooks>(&request, DashboardLooks::NAME).await?;
        written_by(preferences::save_preferences(
            visit.engine(),
            Own(visit.member.clone()),
            JsonBody(form.sent()),
        ))
        .await
    };
    let written = written.await;
    if written.is_ok() && is_from_htmx(&request.headers) {
        return Ok(StatusCode::NO_CONTENT.into_response());
    }
    let opened = OpenedPage::of(&visit, &request, PATH);
    Ok(match written {
        Ok(_) => opened.again(&request, "").await,
        Err(failure) => refused(&request, failure, &opened.address()).await,
    })
}

/// `POST /userSettings/notifications/save`: the answer is the row of the family, as it is
/// kept.
pub async fn save_family(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<NotificationPreference>(NotificationPreference::NAME);
    let (category, written) = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let sent = form.into_form().sent();
            let category = sent["category"].as_str().unwrap_or_default().to_string();
            let written = written_by(notifications::preferences::save_preferences(
                visit.engine(),
                SignedIn(visit.member.session.clone()),
                JsonBody(sent),
            ));
            (category, written.await)
        }
        Err(form) => return Ok(why_refused(form.forms()).into_response()),
    };
    if !is_from_htmx(&request.headers) {
        let opened = OpenedPage::of(&visit, &request, PATH);
        return Ok(match written {
            Ok(_) => opened.again(&request, "").await,
            Err(failure) => refused(&request, failure, &opened.address()).await,
        });
    }
    let user_id = &visit.member.session.user_id;
    let here = link_to(visit.guild_id(), PATH);
    let Some(row) = FamilyRow::read(&engine.db, user_id, &category, here).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let row = render_page(request, FAMILY, None, "row", &row);
    Ok(match written {
        Ok(_) => row,
        Err(_) => saying_failed(row, &text("ntf_prefs_error")),
    })
}

/// What to say of a deed that is done.
enum Said {
    Done(String),
    Partly(String),
    Nothing,
}

/// `POST /userSettings/widget/{deed}`
pub async fn act_on_widget(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let deed = request.get_path("deed").unwrap_or_default().to_string();
    let failed = match deed.as_str() {
        "activate" => "pwp_activate_failed",
        "deactivate" => "pwp_disable_failed",
        "refresh" => "pulse_refresh_error",
        "refresh-all" => "pwp_refresh_all_failed",
        "rotate-token" => "pwp_token_rotate_failed",
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    check_action(&request).await?;
    let (engine_here, member) = (visit.engine(), Own(visit.member.clone()));
    let written = match deed.as_str() {
        "activate" => written_by(pushing::activate(engine_here, member)).await,
        "deactivate" => written_by(pushing::deactivate(engine_here, member)).await,
        "refresh" => written_by(pushing::refresh(engine_here, member)).await,
        "refresh-all" if visit.member.access.can_manage_settings() => {
            written_by(pushing::refresh_all(engine_here, visit.member.clone())).await
        }
        "refresh-all" => Err(admins_only()),
        _ => written_by(widget::renew_token(engine_here, member)).await,
    };
    let opened = OpenedPage::of(&visit, &request, PATH);
    let answer = match written {
        Ok(answer) => answer,
        Err(failure) => {
            // The page only says what failed.
            let status = match &failure {
                Failure::Refused(status, _) => *status,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            let failure = Failure::refused_with(status, &text(failed), failure.code());
            return Ok(refused(&request, failure, &opened.address()).await);
        }
    };
    let said = result_message(&deed, &answer);
    if !is_from_htmx(&request.headers) {
        let said = match &said {
            Said::Done(said) | Said::Partly(said) => said,
            Said::Nothing => "",
        };
        return Ok(opened.again(&request, said).await);
    }
    let page = show(&engine, &visit, request, opened.tab == WIDGET).await?;
    Ok(match said {
        Said::Done(said) => with_failure_message(page, &said),
        Said::Partly(said) => saying_partly(page, &said),
        Said::Nothing => page,
    })
}

fn result_message(deed: &str, answer: &Value) -> Said {
    let pushed = &answer["pushResult"];
    match deed {
        "activate" if pushed["ok"] == false => {
            let why = pushed["error"].as_str().filter(|why| !why.is_empty());
            Said::Partly(why.map_or_else(|| text("pwp_sync_failed"), str::to_string))
        }
        "activate" => Said::Done(text("pwp_synced")),
        "deactivate" => Said::Done(text("pwp_disabled")),
        "rotate-token" => Said::Done(text("pwp_token_rotated")),
        "refresh" if pushed["ok"] == true => Said::Done(text("pwp_refreshed")),
        "refresh-all" => {
            let count = |name: &str| answer[name].as_i64().unwrap_or_default().to_string();
            let (success, failed) = (count("success"), count("failed"));
            let failures = answer["failures"].as_array().map(Vec::as_slice);
            let failures = failures.unwrap_or_default();
            let details: Vec<String> = failures
                .iter()
                .map(|failure| {
                    let part = |name: &str| failure[name].as_str().unwrap_or_default();
                    format!("{}: {}", part("userId"), part("error"))
                })
                .collect();
            let details = details.join(" · ");
            let values = [
                ("success", success.as_str()),
                ("failed", failed.as_str()),
                ("details", details.as_str()),
            ];
            if failures.is_empty() {
                Said::Done(text_with("pwp_refresh_all_done", &values))
            } else {
                Said::Partly(text_with("pwp_refresh_all_partial", &values))
            }
        }
        _ => Said::Nothing,
    }
}
