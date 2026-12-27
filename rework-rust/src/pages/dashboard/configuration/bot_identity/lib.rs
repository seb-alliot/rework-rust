//! `/dashboard/{guild_id}/custom-bot`, as `CustomBot.svelte`: the profile Kotbo
//! wears on this server, or that of the server's own bot; the way to that bot,
//! step by step, down to the switch; and the dashboard on the server's domain.
mod bot_answers;
mod page_content;
mod profile_and_steps;
mod profile_writes;
mod routes;
mod texts;

use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*, success,
};

use base_web::response::Failure;
use bot_answers::{Answer, Checks};
use dashboard_frame::visit::member_visit::Visit;
use forms_custom_bot::BotProfile;
use page_content::{identity_fingerprint, show};
use profile_writes::{change_bot, connect_bot, save_profile};
use tools::{
    forms::htmx_forms::{is_from_htmx, saying_failed, with_failure_message},
    page::page_links::link_to,
    writing::translated_texts::text,
};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/configuration/bot_identity.html";

/// All of it, for htmx. What changes neither the profile nor its form takes only
/// some parts of it, so that the edits stay.
const PART: &str = "pages/dashboard/configuration/_bot_identity_content.html";

const WHOLE: &str = "#custom-bot";

/// The part of the server's own bot, as htmx names it.
const OWN_BOT: &str = "cb-own-bot";

const PATH: &str = "/custom-bot";

const PORTAL: &str = "https://discord.com/developers/applications";

// ── What the bot answers ────────────────────────────────────────────────────

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
struct OwnBot {
    switched: bool,
    bot_in_guild: bool,
    kotbo_in_guild: bool,
    invite_permissions: String,
    kotbo_client_id: String,
}

// ── What the page shows ─────────────────────────────────────────────────────

#[derive(Default, Deserialize)]
pub struct Asked {
    /// How many times the bot being started was read again.
    waiting: Option<usize>,
    /// What the page shows of the bot: nothing is drawn while it is the same.
    seen: Option<String>,
    /// Whether the bot was invited.
    invited: Option<String>,
}

/// What a change adds to the page.
#[derive(Default)]
struct Just {
    /// The next time to read a bot that starts, in `WAITS`.
    waiting: Option<usize>,
    checks: Option<Checks>,
    /// The profile once sent, emptied: its images aren't there any more.
    profile_form: Option<BotProfile>,
}

pub async fn custom_bot(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let answer = visit.ask_bot::<Answer>(PATH).await;
    let mut just = Just::default();
    if is_from_htmx(&request.headers) {
        let same = || StatusCode::NO_CONTENT.into_response();
        let own = answer.as_ref().and_then(|answer| answer.own_bot.as_ref());
        let config = answer.as_ref().and_then(|answer| answer.config.as_ref());
        if asked.invited.is_some() {
            match own {
                None => {
                    let why = text("common_read_failed");
                    return Err(Failure::refused(StatusCode::BAD_GATEWAY, &why));
                }
                Some(own) if !own.bot_in_guild => {
                    return Ok(saying_failed(same(), &text("cbd_invite_not_yet")));
                }
                Some(_) => {}
            }
        }
        if let Some(seen) = &asked.seen {
            let is_same = own
                .zip(config)
                .is_none_or(|(own, config)| *seen == identity_fingerprint(own, config));
            if is_same {
                return Ok(same());
            }
        }
        if let Some(read) = asked.waiting {
            let is_known =
                config.is_some_and(|config| config.is_running || config.last_error.is_some());
            just.waiting = (!is_known).then_some(read.saturating_add(1));
        }
    }
    show(&engine, &visit, request, answer, just).await
}

/// The page as it is after a change, with what there is to say; what failed goes
/// first.
async fn show_page_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    just: Just,
    said: Option<String>,
    failed: Option<String>,
) -> Result<Response, Failure> {
    if !is_from_htmx(&request.headers) {
        if let Some(said) = failed.or(said) {
            success!(request.notices => said);
        }
        return Ok(Redirect::to(&link_to(visit.guild_id(), PATH)).into_response());
    }
    let answer = visit.ask_bot::<Answer>(PATH).await;
    let part = show(engine, visit, request, answer, just).await?;
    Ok(match (failed, said) {
        (Some(failed), _) => saying_failed(part, &failed),
        (None, Some(said)) => with_failure_message(part, &said),
        (None, None) => part,
    })
}
