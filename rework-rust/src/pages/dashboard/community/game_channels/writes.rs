//! What the page changes. All is written here but the riddle that starts again and the
//! channel it moves to: the bot posts it.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Asked, PATH, Tab, show};
use crate::{
    common::{request::JsonBody, response::Failure},
    formulaires::fun::{GameChannels, WrittenRiddle},
    guild::fun::{emoji_riddles, restarts, settings_changes},
    pages::dashboard::{
        community::bot_deeds::refused_by,
        shared::{
            htmx_forms::{
                check_action, is_from_htmx, moved_to, refused, saying, telling_in_page, why_refused,
            },
            member_visit::Visit,
            opened_page::OpenedPage,
            page_links::link_to,
            route_answers::{path_with, read_answer_or_why},
            translated_texts::text,
        },
    },
};

/// What the page says once saved, then what a notification says.
const SAVED: [&str; 2] = ["fun_save_success", "api_ok_update_fun_config"];

/// The tab of the riddles, in the address.
const RIDDLES: &str = "riddles";

/// `POST /fun/{tab}`: the channels of the games and their rules.
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<GameChannels>(GameChannels::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => change(&visit, Value::Object(form.into_form().settings())).await,
        Err(form) => Err(why_refused(form.forms())),
    };
    answer(&engine, &visit, request, written, SAVED).await
}

/// `POST /fun/given-riddles/{state}`: `on` or `off`, the riddles the bot comes with.
pub async fn switch_given_riddles(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let is_on = request.get_path("state") == Some("on");
    let written = change(&visit, json!({ "funEmojiRiddleUseDefaults": is_on })).await;
    answer(&engine, &visit, request, written, SAVED).await
}

/// `PATCH /fun`. The request is the one of the member: the route hands it over to the
/// bot when a riddle is to be posted.
async fn change(visit: &Visit, sent: Value) -> Result<Value, Failure> {
    let request = visit.request_with(Method::PATCH, PATH, &sent);
    let member = visit.member.clone();
    read_answer_or_why::<Value>(settings_changes::write(visit.engine(), member, request))
        .await
        .map_err(refused_by)
}

/// `POST /fun/games/{game}/restart`
pub async fn restart(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let (own, member) = (visit.engine(), visit.member.clone());
    let (written, said) = match request.get_path("game") {
        Some("counting") => (
            read_answer_or_why::<Value>(restarts::counting(own, member)).await,
            ["fun_reset_counting_toast", "api_ok_reset_counting_game"],
        ),
        Some("guess-number") => (
            read_answer_or_why::<Value>(restarts::number_to_guess(own, member)).await,
            ["fun_reset_guess_toast", "api_ok_reset_guess_number_game"],
        ),
        Some("word-chain") => (
            read_answer_or_why::<Value>(restarts::word_chain(own, member)).await,
            ["fun_reset_wordchain_toast", "api_ok_reset_word_chain_game"],
        ),
        Some("emoji-riddle") => (
            visit
                .send_to_bot(Method::POST, "/fun/emoji-riddle/reset", &json!({}))
                .await,
            [
                "fun_reset_emojiriddle_toast",
                "api_ok_reset_emoji_riddle_game",
            ],
        ),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let written = written.map_err(refused_by);
    answer(&engine, &visit, request, written, said).await
}

/// `POST /fun/riddles/add`
pub async fn add_riddle(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match riddle_in(&request).await {
        Ok(riddle) => {
            let member = visit.member.clone();
            read_answer_or_why::<Value>(emoji_riddles::add(visit.engine(), member, riddle))
                .await
                .map_err(refused_by)
        }
        Err(failure) => Err(failure),
    };
    show_riddles(
        &engine,
        &visit,
        request,
        written,
        "api_ok_create_emoji_riddle",
        true,
    )
    .await
}

/// `POST /fun/riddles/{riddle_id}/change`
pub async fn change_riddle(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match riddle_in(&request).await {
        Ok(riddle) => {
            let id = request.get_path("riddle_id").unwrap_or_default();
            read_answer_or_why::<Value>(async {
                let named = path_with("riddle_id", id)?;
                emoji_riddles::change(visit.engine(), visit.member.clone(), named, riddle).await
            })
            .await
            .map_err(refused_by)
        }
        Err(failure) => Err(failure),
    };
    show_riddles(
        &engine,
        &visit,
        request,
        written,
        "api_ok_update_emoji_riddle",
        false,
    )
    .await
}

/// `POST /fun/riddles/{riddle_id}/remove`. The page said it already, before it was sent.
pub async fn remove_riddle(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = request.get_path("riddle_id").unwrap_or_default();
    let written = read_answer_or_why::<Value>(async {
        let named = path_with("riddle_id", id)?;
        emoji_riddles::remove(visit.engine(), visit.member.clone(), named).await
    })
    .await
    .map_err(refused_by);
    let opened = OpenedPage::of(&visit, &request, PATH);
    if let Err(failure) = written {
        return Ok(refused(&request, failure, &opened.address()).await);
    }
    if !is_from_htmx(&request.headers) {
        let said = text("api_ok_delete_emoji_riddle");
        return Ok(opened.again(&request, &said).await);
    }
    let asked = opened.asked::<Asked>();
    show(&engine, &visit, request, RIDDLES, &asked).await
}

async fn riddle_in(request: &Page) -> Result<JsonBody, Failure> {
    let form = request.form::<WrittenRiddle>(WrittenRiddle::NAME);
    match ValidationForm::try_form(form, request).await {
        Ok(form) => match form.into_form().body() {
            Some(body) => Ok(JsonBody(body)),
            None => Err(Failure::refused(
                StatusCode::BAD_REQUEST,
                &text("fun_riddles_error_incomplete"),
            )),
        },
        Err(form) => Err(why_refused(form.forms())),
    }
}

/// The riddles, which say `said`, with an empty form to go on with when `is_added`; or
/// why it was refused, the form staying as it is.
async fn show_riddles(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Value, Failure>,
    said: &str,
    is_added: bool,
) -> Result<Response, Failure> {
    if let Err(failure) = written {
        let opened = OpenedPage::of(visit, &request, PATH);
        return Ok(refused(&request, failure, &opened.address()).await);
    }
    let asked = Asked {
        new: is_added.then(|| "1".to_string()),
        edit: None,
    };
    let mut here = link_to(visit.guild_id(), &Tab::Riddles.path());
    if is_added {
        here.push_str("?new=1");
    }
    let said = text(said);
    if !is_from_htmx(&request.headers) {
        success!(request.notices => said);
        return Ok(Redirect::to(&here).into_response());
    }
    let page = show(engine, visit, request, RIDDLES, &asked).await?;
    Ok(moved_to(saying(page, &said), &here))
}

/// The tab the form was sent from, which says `said`, and `notified` in a
/// notification; or why it was refused.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Value, Failure>,
    [said, notified]: [&str; 2],
) -> Result<Response, Failure> {
    let opened = OpenedPage::of(visit, &request, PATH);
    if let Err(failure) = written {
        return Ok(refused(&request, failure, &opened.address()).await);
    }
    let said = text(said);
    if !is_from_htmx(&request.headers) {
        return Ok(opened.again(&request, &said).await);
    }
    let asked = opened.asked::<Asked>();
    let page = show(engine, visit, request, &opened.tab, &asked).await?;
    Ok(telling_in_page(page, &said, &[text(notified)]))
}
