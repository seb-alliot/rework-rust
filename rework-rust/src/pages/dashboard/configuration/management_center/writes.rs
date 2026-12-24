//! What the forms of the page write: the language and the time of the bot, the
//! settings of the whole server, those of a section and who may use it. The rules
//! of the member's file are in `member_file_writes`.
use std::future::Future;

use runique::{
    axum::{extract::rejection::QueryRejection, http::Method},
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Asked, Section, done, refusal};
use crate::cache::shared_with_bot::forget_server_at_once;
use crate::common::{request::JsonBody, response::Failure};
use crate::discord::server;
use crate::formulaires::{
    management_center::{AccessRules, Holders, SectionLine, SharedSettings, WrittenSection},
    server_settings::{BotLanguage, TimeZone},
};
use crate::guild::{journal, notifications::feature_settings::is_listed, settings, timezone};
use crate::pages::dashboard::{
    configuration::modules::apply_sent_preset,
    shared::{
        htmx_forms::{refused, why_refused},
        member_visit::Visit,
        refusal_texts,
        route_answers::read_long_answer_or_say,
        translated_texts::text,
    },
};

type AskedPage = Result<Query<Asked>, QueryRejection>;

/// `POST /management/language`: the bot writes its published panels again in the
/// new language.
pub async fn save_language(
    Extension(engine): Extension<AEngine>,
    asked: AskedPage,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let written = async {
        let form = accepted::<BotLanguage>(&request, BotLanguage::NAME).await?;
        // None is that of the Discord server.
        let body = json!({ "language": form.cleaned::<String>("language") });
        let answer = visit.send_to_bot(Method::PATCH, "/language", &body).await;
        answer.map_err(|why| Failure::refused(why.status, &refusal_texts::why(why)))
    };
    let written = written.await.map(|_| ());
    answer(&engine, &visit, request, Section::Apercu, asked, written).await
}

/// `POST /management/timezone`.
pub async fn save_timezone(
    Extension(engine): Extension<AEngine>,
    asked: AskedPage,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let written = async {
        let form = accepted::<TimeZone>(&request, TimeZone::NAME).await?;
        let body = json!({ "timezone": form.cleaned::<String>("timezone") });
        let write = timezone::write(visit.engine(), visit.member.clone(), JsonBody(body));
        said_by(write).await
    };
    let written = written.await;
    answer(&engine, &visit, request, Section::Apercu, asked, written).await
}

/// `POST /management/settings`.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    asked: AskedPage,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let written = async {
        let form = accepted::<SharedSettings>(&request, SharedSettings::NAME).await?;
        let body = JsonBody(form.changes());
        said_by(settings::write(visit.engine(), visit.member.clone(), body)).await
    };
    let written = written.await;
    answer(&engine, &visit, request, Section::Salons, asked, written).await
}

/// `POST /management/section?feature=`: where the bot writes for that section.
pub async fn save_section(
    Extension(engine): Extension<AEngine>,
    asked: AskedPage,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let written = async {
        let key = match &asked {
            Ok(Query(asked)) => asked.feature.clone().unwrap_or_default(),
            Err(_) => String::new(),
        };
        let form = accepted::<SectionLine>(&request, SectionLine::NAME).await?;
        let guild_id = visit.guild_id();
        if !is_listed(&key) || !form.write(&engine.db, guild_id, &key).await? {
            return Err(Failure::refused(
                StatusCode::NOT_FOUND,
                &text("save_failed"),
            ));
        }
        forget_server_at_once(&engine, guild_id).await;
        let details = format!("Configuration du module \"{key}\" mise à jour.");
        note(&engine, &visit, "Mise à jour module", &details).await;
        Ok(())
    };
    let written = written.await;
    answer(&engine, &visit, request, Section::Salons, asked, written).await
}

/// `POST /management/rights`: the rules of the sections that changed.
pub async fn save_rights(
    Extension(engine): Extension<AEngine>,
    asked: AskedPage,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let written = write_rights(&engine, &visit, &request).await;
    answer(&engine, &visit, request, Section::Acces, asked, written).await
}

async fn write_rights(engine: &AEngine, visit: &Visit, request: &Page) -> Result<(), Failure> {
    let form = accepted::<AccessRules>(request, AccessRules::NAME).await?;
    let guild_id = visit.guild_id();
    // A role deleted, or held by a bot, can't have a rule: nobody could take it away.
    // Discord out of reach, all are kept.
    let server = server::server(guild_id).await.ok();
    let may_hold = |id: &str| match server.as_deref() {
        Some(Some(server)) => server
            .roles
            .iter()
            .any(|role| role.id == id && !role.managed),
        _ => true,
    };
    let transaction = request.db_atomic().await?;
    let written = form.write(&transaction, guild_id, may_hold).await?;
    transaction.commit().await?;
    if written.is_empty() {
        return Ok(());
    }
    forget_server_at_once(engine, guild_id).await;
    for WrittenSection { key, rules } in &written {
        let (action, details) = match form.holders() {
            Holders::Roles => (
                "Mise à jour accès rôle",
                format!("Accès rôles pour le module \"{key}\" mis à jour ({rules} rôles)."),
            ),
            Holders::Keys => (
                "Mise à jour accès clés MCP",
                format!("Accès des clés MCP pour le module \"{key}\" mis à jour ({rules} clés)."),
            ),
        };
        note(engine, visit, action, &details).await;
    }
    Ok(())
}

/// `POST /management/preset`: the bot turns a set of modules on.
pub async fn apply_preset(
    Extension(engine): Extension<AEngine>,
    asked: AskedPage,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let written = apply_sent_preset(&engine, &visit, &request).await;
    answer(&engine, &visit, request, Section::Acces, asked, written).await
}

/// The form `F` as it was sent, or why it is refused.
async fn accepted<F: RuniqueForm>(request: &Page, name: &'static str) -> Result<F, Failure> {
    match ValidationForm::try_form(request.form::<F>(name), request).await {
        Ok(form) => Ok(form.into_form()),
        Err(form) => Err(why_refused(form.forms())),
    }
}

/// What one of our routes answers to a write.
async fn said_by(write: impl Future<Output = impl IntoResponse>) -> Result<(), Failure> {
    let written = read_long_answer_or_say::<Value>(write).await;
    written.map(|_| ()).map_err(refusal)
}

async fn note(engine: &AEngine, visit: &Visit, action: &str, details: &str) {
    let entry = journal::Entry {
        module: "Configuration",
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(&engine.db, &visit.member, entry).await;
}

/// The page as it is then, or why nothing was written.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    section: Section,
    asked: AskedPage,
    written: Result<(), Failure>,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    match written {
        Ok(()) => done(engine, visit, request, section, &asked).await,
        Err(failure) => {
            let back = asked.address(section, visit.guild_id());
            Ok(refused(&request, failure, &back).await)
        }
    }
}
