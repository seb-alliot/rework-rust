//! What the page of the nicknames writes: the words refused here, the settings
//! by the bot, which copies them to Discord's AutoMod.
use runique::{
    axum::extract::rejection::QueryRejection,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{MODULE, Sent, TAB, show};
use base::common::web::response::Failure;
use formulaires::nicknames::{AllowedNickname, BannedWord, BannedWordSwitch, ExemptMember};
use guild_automod::{banned_words, nickname_moderation};
use guild_core::modules::switch;
use pages_core::dashboard::{
    security::{
        answers::{check_action, check_token, from_bot, show_page_again},
        filter_tabs::filter_page,
    },
    shared::{
        forms::htmx_forms::{is_from_htmx, refused, why_refused},
        page::member_visit::{OwnVisit, Visit},
        writing::translated_texts::text,
    },
};

/// The switches, as the bot names them.
const SWITCHES: [&str; 6] = [
    "onJoin",
    "onUpdate",
    "checkInvisible",
    "checkGlobal",
    "checkCustom",
    "discordAutoModSync",
];

/// The list of words shown when the button was clicked.
#[derive(Default, Deserialize)]
pub struct Shown {
    #[serde(default)]
    from: String,
}

/// `POST /security/filters/nicknames`: a word more.
pub async fn add_word(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    banned_words::check_write(&engine.db, &visit.member).await?;
    let sent = request.form::<BannedWord>(BannedWord::NAME);
    let added = match ValidationForm::try_form(sent, &request).await {
        Ok(sent) => banned_words::add(&engine, &visit.member, &sent.word(), &sent.category()).await,
        Err(form) => return show(&engine, &visit, request, true, Sent::word(form)).await,
    };
    answer(&engine, &visit, request, true, added).await
}

/// `POST /security/filters/nicknames/words/{word_id}/{change}`: `switch` or
/// `remove`.
pub async fn change_word(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let word_id = request.get_path("word_id").unwrap_or_default();
    let changed = match request.get_path("change") {
        Some("switch") => {
            banned_words::check_write(&engine.db, &visit.member).await?;
            let sent = request.form::<BannedWordSwitch>(BannedWordSwitch::NAME);
            match ValidationForm::try_form(sent, &request).await {
                Ok(form) => {
                    banned_words::switch(&engine, &visit.member, word_id, form.is_on()).await
                }
                Err(form) => Err(why_refused(form.forms())),
            }
        }
        Some("remove") => match check_token(&request) {
            Ok(()) => banned_words::remove(&engine, &visit.member, word_id).await,
            Err(why) => Err(why),
        },
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, true, changed).await
}

/// `POST /security/filters/nicknames/settings/{change}`
pub async fn change_settings(
    Extension(engine): Extension<AEngine>,
    shown: Result<Query<Shown>, QueryRejection>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    nickname_moderation::check_write(&engine.db, &visit.member).await?;
    let is_own = shown.unwrap_or_default().0.from != "global";
    let change = request.get_path("change").unwrap_or_default().to_string();
    let changed = match change.as_str() {
        "resume" => match check_action(&request).await {
            Ok(()) => resume(&engine, &visit).await,
            Err(why) => Err(why),
        },
        "switch" | "allow" | "disallow" | "exempt" | "check" => {
            match body_of(&engine, &visit, &request, &change).await {
                Ok(body) => save(&visit, &body).await,
                Err(why) => Err(why),
            }
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, is_own, changed).await
}

async fn save(visit: &Visit, body: &Value) -> Result<(), Failure> {
    visit
        .send_to_bot(Method::PATCH, "/nickname-moderation", body)
        .await
        .map(|_| ())
        .map_err(from_bot)
}

/// The module is on, but its checks were off.
async fn resume(engine: &AEngine, visit: &Visit) -> Result<(), Failure> {
    let body = json!({ "status": "active" });
    let answer = visit
        .send_to_bot(Method::PUT, &format!("/modules/{MODULE}"), &body)
        .await
        .map_err(from_bot)?;
    switch::record_answer(engine, &visit.member, answer).await
}

/// What the bot saves for `change`. It takes a list whole: it is read here, one
/// item is added or taken out.
async fn body_of(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
    change: &str,
) -> Result<Value, Failure> {
    // Those two have a form of their own, which checks its token.
    if !matches!(change, "allow" | "exempt") {
        check_action(request).await?;
    }
    let sent = request.prisme.checked_data();
    let sent = |name: &str| sent.and_then(|sent| sent.get(name));
    let without = |list: Vec<String>, name: &str| -> Vec<String> {
        let kept = list.into_iter().filter(|item| sent(name) != Some(item));
        kept.collect()
    };
    let (mut nicknames, mut members) =
        nickname_moderation::exceptions(&engine.db, visit.guild_id()).await?;
    Ok(match change {
        "switch" => {
            let switched = SWITCHES
                .into_iter()
                .find_map(|name| sent(name).map(|value| (name, value == "true")));
            let Some((name, is_on)) = switched else {
                let why = text("save_failed");
                return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
            };
            json!({ name: is_on })
        }
        "allow" => {
            let form = request.form::<AllowedNickname>(AllowedNickname::NAME);
            match ValidationForm::try_form(form, request).await {
                Ok(form) => nicknames.push(form.nickname()),
                Err(form) => return Err(why_refused(form.forms())),
            }
            json!({ "whitelist": nicknames })
        }
        "disallow" => json!({ "whitelist": without(nicknames, "nickname") }),
        "exempt" => {
            let form = request.form::<ExemptMember>(ExemptMember::NAME);
            match ValidationForm::try_form(form, request).await {
                Ok(form) => members.push(form.member_id()),
                Err(form) => return Err(why_refused(form.forms())),
            }
            json!({ "bypass": members })
        }
        _ => json!({ "bypass": without(members, "member") }),
    })
}

/// The page as it is once written: its parts for htmx, opened again otherwise.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    is_own: bool,
    written: Result<(), Failure>,
) -> Result<Response, Failure> {
    let list = if is_own { "" } else { "/global" };
    let page = filter_page(visit.guild_id(), &format!("{TAB}{list}"));
    if let Err(why) = written {
        return Ok(refused(&request, why, &page).await);
    }
    if is_from_htmx(&request.headers) {
        return show(engine, visit, request, is_own, Sent::default()).await;
    }
    Ok(show_page_again(&request, None, &page).await)
}
