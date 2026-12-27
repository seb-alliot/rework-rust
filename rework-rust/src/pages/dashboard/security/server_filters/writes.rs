//! What the page changes: the filters, the servers and the rules.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{TAB, filters_form, rules::targets, show};
use base_web::response::Failure;
use dashboard_frame::{
    security::{
        answers::{from_bot, show_page_again},
        filter_tabs::filter_page,
    },
    visit::member_visit::{OwnVisit, Visit},
};
use forms_file_filters::{FileRule, ServerFilters};
use guild_raid_protection::{content::file_rules, settings};
use tools::forms::htmx_forms::{
    check_action, check_token, is_from_htmx, refused, save_in_row_of_server, saved_form, sent_field,
};

/// A form refused, with its errors, or the one just saved.
#[derive(Default)]
pub(super) struct Sent {
    pub(super) filters: Option<(ServerFilters, Vec<String>)>,
    pub(super) rule: Option<FileRule>,
}

/// `POST /security/filters/servers`
pub async fn save_filters(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    settings::check_write(&engine.db, &visit.member).await?;
    let row = settings::of_server(&engine.db, visit.guild_id()).await?;
    let (mut form, servers) = filters_form(&request, &row);
    form.turn_on(sent_field(&request, ServerFilters::TURNED_ON));
    save_in_row_of_server(form.forms_mut(), ServerFilters::NAME, visit.guild_id());
    let (form, is_saved) = match ValidationForm::try_form(form, &request).await {
        Ok(accepted) => match Box::pin(accepted.save(&engine.db)).await {
            Ok(form) => (form, true),
            Err(form) => (form, false),
        },
        Err(form) => (form, false),
    };
    if is_saved {
        settings::tell_settings_changed(&engine, &visit.member).await;
        if !is_from_htmx(&request.headers) {
            let page = filter_page(visit.guild_id(), TAB);
            return Ok(show_page_again(&request, Some("am_toast_saved"), &page).await);
        }
    }
    let sent = Sent {
        filters: Some((form, servers)),
        ..Default::default()
    };
    let shown = show(&engine, &visit, request, sent).await?;
    Ok(if is_saved { saved_form(shown) } else { shown })
}

/// `POST …/servers/listed`: a server more, from an invitation that the bot reads
/// on Discord.
pub async fn add_server(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    settings::check_write(&engine.db, &visit.member).await?;
    let added = match check_token(&request) {
        Ok(()) => {
            let sent = request.prisme.checked_data();
            let invite = sent.and_then(|sent| sent.get("invite"));
            visit
                .send_to_bot(
                    Method::POST,
                    "/raid-protection/other-servers",
                    &json!({ "invite": invite }),
                )
                .await
                .map(|_| ())
                .map_err(from_bot)
        }
        Err(why) => Err(why),
    };
    answer(&engine, &visit, request, added).await
}

/// `POST …/servers/file-rules`: what a channel or a category accepts.
pub async fn add_rule(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    file_rules::check_write(&engine.db, &visit.member).await?;
    let mut form = request.form::<FileRule>(FileRule::NAME);
    form.offer(targets(&visit).await);
    let added = match ValidationForm::try_form(form, &request).await {
        Ok(form) => file_rules::save_rule(&engine, &visit.member, form.rule()).await,
        Err(form) => {
            let sent = Sent {
                rule: Some(form),
                ..Default::default()
            };
            return show(&engine, &visit, request, sent).await;
        }
    };
    answer(&engine, &visit, request, added).await
}

/// `POST …/servers/file-rules/{rule_id}/remove`
pub async fn remove_rule(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let rule_id = request.get_path("rule_id").unwrap_or_default();
    let removed = match check_action(&request).await {
        Ok(()) => file_rules::remove(&engine, &visit.member, rule_id).await,
        Err(why) => Err(why),
    };
    answer(&engine, &visit, request, removed).await
}

/// What a button answers: the parts as they are now, or why it is refused.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<(), Failure>,
) -> Result<Response, Failure> {
    let page = filter_page(visit.guild_id(), TAB);
    if let Err(why) = written {
        return Ok(refused(&request, why, &page).await);
    }
    if is_from_htmx(&request.headers) {
        return show(engine, visit, request, Sent::default()).await;
    }
    Ok(show_page_again(&request, None, &page).await)
}
