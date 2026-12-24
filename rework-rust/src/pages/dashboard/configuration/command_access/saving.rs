//! The access saved.
use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*, success,
};

use super::{Asked, MODULE, State, commands::command_form, show};
use base::{cache::shared_with_bot::forget_server_at_once, common::web::response::Failure};
use formulaires::command_access::CommandSwitches;
use guild_core::{
    features::sections::{self, Sections},
    journal,
};
use guild_economy::command_rules::Rule;
use pages_core::dashboard::shared::{
    answers::route_answers::read_state,
    forms::htmx_forms::{is_from_htmx, refused, saved_form, why_refused},
    page::member_visit::OwnVisit,
    writing::translated_texts::text,
};

/// `POST /command-access`: the rule of the command `?command=` names, else the
/// switches of those shown.
pub async fn save_access(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let (db, id) = (&engine.db, visit.guild_id());
    let rights = Sections::of(db, &visit.member, MODULE)
        .await?
        .rights(MODULE);
    if !visit.member.access.can_manage_settings() && !rights.can_configure {
        return Err(sections::admins_only());
    }
    let count = if let Some(command) = &asked.command {
        let Some(State {
            command_catalog,
            command_restrictions,
        }) = read_state(&visit).await
        else {
            let failure = Failure::refused(StatusCode::BAD_GATEWAY, &text("common_error_occurred"));
            return Ok(refused(&request, failure, &asked.address(id)).await);
        };
        if !command_catalog.iter().any(|known| known.name == *command) {
            return Ok(StatusCode::NOT_FOUND.into_response());
        }
        let rule = rule_of(command, command_restrictions);
        let form = command_form(&visit, &request, &rule).await;
        match ValidationForm::try_form(form, &request).await {
            Ok(rule) => rule.write(db, id, command).await?,
            Err(form) => return show(&engine, &visit, request, &asked, Some(form)).await,
        }
    } else {
        let sent = request.form::<CommandSwitches>(CommandSwitches::NAME);
        match ValidationForm::try_form(sent, &request).await {
            Ok(switches) => switches.write(db, id).await?,
            Err(form) => {
                let failure = why_refused(form.forms());
                return Ok(refused(&request, failure, &asked.address(id)).await);
            }
        }
    };
    let details = format!("{count} règle(s) de commande enregistrée(s).");
    journal::note(
        db,
        &visit.member,
        journal::Entry {
            module: "Dashboard",
            action: "Sauvegarde restrictions commandes",
            details: &details,
            kind: "Manuel",
            channel_id: None,
        },
    )
    .await;
    forget_server_at_once(&engine, id).await;
    if !is_from_htmx(&request.headers) {
        success!(request.notices => text("commands_saved_toast"));
        return Ok(Redirect::to(&asked.address(id)).into_response());
    }
    Ok(saved_form(
        show(&engine, &visit, request, &asked, None).await?,
    ))
}

/// The rule of `command` among `rules`: open to all when it has none.
pub(super) fn rule_of(command: &str, rules: Vec<Rule>) -> Rule {
    rules
        .into_iter()
        .find(|rule| rule.command_name == command)
        .unwrap_or_else(|| Rule::open(command))
}
