//! The settings of the sanctions.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{self, Value},
        *,
    },
};

use super::sent_field;
use crate::{appeal_writes, show, tab_named, tab_pages::history::Asked};
use base::common::web::{request::JsonBody, response::Failure};
use form_shared::page_form::PageForm;
use formulaires::security::{Kind, Setting};
use guild_moderation::{ban_appeals, formulaires::AppealSettings, repeat_offences::table_changes};
use guild_settings as settings;
use page_settings_cards::read_sent;
use pages_core::dashboard::{
    security::answers::show_page_again,
    shared::{
        answers::route_answers::read_long_answer_or_say,
        forms::htmx_forms::{is_from_htmx, refused, saved_form, why_refused},
        page::member_visit::Visit,
    },
};

/// `POST /security/sanctions/{tab}`: the settings of the sanctions, or those of the
/// appeals.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let tab = tab_named(request.get_path("tab").unwrap_or_default());
    let (written, asked, said) = match tab {
        "settings" => (
            write_settings(&engine, &visit, &request).await,
            Asked::default(),
            "sc_settings_saved",
        ),
        "appeals" => (
            appeal_writes::write_config(&engine, &visit, &request).await,
            Asked(vec![("view".to_string(), "config".to_string())]),
            "ba_config_saved",
        ),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let page = asked.address(&crate::address_of(tab, visit.guild_id()));
    if let Err(why) = written {
        return Ok(refused(&request, why, &page).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(show_page_again(&request, Some(said), &page).await);
    }
    Ok(saved_form(
        show(&engine, &visit, request, tab, asked).await?,
    ))
}

async fn write_settings(engine: &AEngine, visit: &Visit, request: &Page) -> Result<(), Failure> {
    let asked = [
        ("moderatorRoleId", Kind::Text),
        ("sanctionAlertChannelId", Kind::Text),
        ("propagateSanctions", Kind::Switch),
        ("sanctionReportEnabled", Kind::Switch),
        ("sanctionReportSkipBots", Kind::Switch),
    ];
    let mut changes = read_sent(request, [], asked.map(setting).into()).await?;
    let channel = &mut changes["sanctionAlertChannelId"];
    if *channel == "" {
        *channel = Value::Null;
    }
    let saved = read_long_answer_or_say::<Value>(settings::save_settings(
        visit.engine(),
        visit.member.clone(),
        JsonBody(Value::Object(changes)),
    ));
    if let Err(why) = saved.await {
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let tables = serde_json::from_str::<Value>(sent_field(request, "sanctionTables"));
    table_changes::replace(engine, &visit.member, &tables.unwrap_or_default()).await
}

/// `POST /security/sanctions/ban-notice`: whether a ban sends the way to contest
/// it, a setting of the appeals. Its switch shows it already.
pub async fn switch_ban_notice(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let page = crate::address_of("settings", visit.guild_id());
    let form = request.form::<AppealSettings>(AppealSettings::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let notice = form.into_form().ban_notice();
            ban_appeals::save_settings(&engine, &visit.member, &notice).await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    match written {
        Err(why) => Ok(refused(&request, why, &page).await),
        Ok(_) if is_from_htmx(&request.headers) => Ok(StatusCode::NO_CONTENT.into_response()),
        Ok(_) => Ok(show_page_again(&request, None, &page).await),
    }
}

fn setting((name, kind): (&str, Kind)) -> Setting {
    Setting {
        name: name.to_string(),
        kind,
    }
}
