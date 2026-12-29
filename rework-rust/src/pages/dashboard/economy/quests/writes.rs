//! What the page of the quests changes: its form, and the buttons of its list.
use runique::chrono::NaiveDateTime;
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{
    Asked, PATH, TEXTS,
    form::{
        FIELD_TIME, Known, Lists, Offered, RewardRow,
        choices::{Named, kind},
    },
    read, show,
};
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::iso_date;
use dashboard_frame::{
    economy::page_writes::{
        answer_at_once, answer_of_write, instant_in, saying_if_any, sent_form_values,
    },
    visit::{
        member_visit::{OwnVisit, Visit, render_page},
        opened_page::OpenedPage,
    },
};
use form_shared::page_form::{free_line, line_start};
use guild_core::access::Own;
use guild_quests::{
    self as routes,
    formulaires::{MOST_REWARDS, QuestForm, REWARDS},
};
use tools::{
    answers::route_answers::path_with,
    forms::htmx_forms::{check_action, moved_to},
    writing::translated_texts::{Texts, text, texts},
};

const LINE: &str = "pages/dashboard/economy/_quest_reward.html";

/// `POST /quests/save/{quest_id}`, `new` for one more.
pub async fn save(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let zone = visit.timezone(&engine).await?;
    let id = request.get_path("quest_id").unwrap_or("new");
    let said = text(if id == "new" {
        "api_ok_create_quest"
    } else {
        "api_ok_update_quest"
    });
    let saved = match sent_form_values::<QuestForm>(&request).await {
        Ok(mut sent) => {
            // Written on the clock of the server.
            for name in ["activeFrom", "activeUntil"] {
                let at = sent[name].as_str();
                let at = at.and_then(|at| NaiveDateTime::parse_from_str(at, FIELD_TIME).ok());
                let at = at.and_then(|at| instant_in(&zone, at));
                sent[name] = json!(at.map(|at| iso_date(&at.naive_utc())));
            }
            match completed(sent) {
                Ok(quest) => keep(&visit, id, quest).await,
                Err(why) => Err(Failure::refused(StatusCode::BAD_REQUEST, &text(why))),
            }
        }
        Err(failure) => Err(failure),
    };
    let opened = OpenedPage::of(&visit, &request, PATH);
    let opened = if saved.is_ok() {
        opened.asking("")
    } else {
        opened
    };
    if let Some(answer) = answer_at_once(&request, &opened, saved.err(), &said).await {
        return Ok(answer);
    }
    let address = opened.address();
    let part = show(&engine, &visit, request, &Asked::default()).await?;
    Ok(moved_to(saying_if_any(part, &said), &address))
}

/// Without a description, its name says what it is; a reward that isn't picked is left
/// out. `Err`: the name of what to say.
fn completed(mut quest: Value) -> Result<Value, &'static str> {
    let written = |name: &str| quest[name].as_str().unwrap_or_default().trim();
    let name = written("name");
    if name.is_empty() {
        return Err("que_name_required");
    }
    if quest["target"].as_f64().is_none_or(|target| target < 1.0) {
        return Err("que_numbers_invalid");
    }
    if written("description").is_empty() {
        quest["description"] = json!(name);
    }
    if let Some(rewards) = quest[REWARDS].as_array_mut() {
        rewards.retain(|reward| {
            let has = |field: &str| {
                let written = reward[field].as_str().unwrap_or_default();
                !written.trim().is_empty()
            };
            match reward["type"].as_str() {
                Some("LEVEL_XP") => reward["amount"].as_f64().is_some_and(|xp| xp > 0.0),
                Some("ROLE") => has("roleId"),
                Some("ITEM") => has("itemId"),
                Some("GIVEAWAY_ENTRY") => has("giveawayId"),
                _ => has("content"),
            }
        });
    }
    Ok(quest)
}

/// What the form doesn't show of a saved quest stays: whether it is on, its emoji, its
/// team and the points of its clan.
async fn keep(visit: &Visit, id: &str, quest: Value) -> Result<Value, Failure> {
    let member = Own(visit.member.clone());
    if id == "new" {
        return answer_of_write(routes::save_quest(visit.engine(), member, JsonBody(quest))).await;
    }
    let path = path_with("quest_id", id)?;
    let changed = routes::change(visit.engine(), member, path, JsonBody(quest));
    answer_of_write(changed).await
}

/// `POST /quests/{quest_id}/{deed}`: `on`, `off` or `delete`.
pub async fn act_on_quest(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = request.get_path("quest_id").unwrap_or_default();
    let (done, said) = match request.get_path("deed") {
        Some(state @ ("on" | "off")) => {
            let changed = keep(&visit, id, json!({ "enabled": state == "on" })).await;
            (changed, text("api_ok_update_quest"))
        }
        Some("delete") => {
            let member = Own(visit.member.clone());
            let path = path_with("quest_id", id)?;
            let removed = answer_of_write(routes::remove(visit.engine(), member, path)).await;
            (removed, String::new())
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let opened = OpenedPage::of(&visit, &request, PATH);
    if let Some(answer) = answer_at_once(&request, &opened, done.err(), &said).await {
        return Ok(answer);
    }
    let part = show(&engine, &visit, request, &opened.asked()).await?;
    Ok(saying_if_any(part, &said))
}

/// What `pages/dashboard/economy/_quest_reward.html` shows.
#[derive(Serialize)]
struct Line<'a> {
    /// The part of the form the line picks from.
    form: Lists<'a>,
    kind: Named<'static>,
    reward: RewardRow<'a>,
    text: Texts,
}

/// `GET /quests/rewards/line`: one more reward, of the kind `kind`.
pub async fn new_reward(
    Extension(engine): Extension<AEngine>,
    Query(sent): Query<StrMap>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let (quests, offered) =
        tokio::join!(read(&engine, &visit.member), Offered::read(&engine, &visit),);
    let quests = quests?.filter(|(_, rights)| rights.may_write());
    let Some((answer, _)) = quests else {
        return Ok(StatusCode::FORBIDDEN.into_response());
    };
    let kind_id = sent.get("kind").map(String::as_str).unwrap_or_default();
    let Some(kind) = kind(kind_id) else {
        return Ok(StatusCode::BAD_REQUEST.into_response());
    };
    let offered = offered?;
    // The first line is the experience, which isn't among those of the list.
    let mut sent = sent;
    sent.insert(line_start("", REWARDS, 0), String::new());
    let Some(at) = free_line(&sent, "", REWARDS, MOST_REWARDS) else {
        return Ok(StatusCode::NO_CONTENT.into_response());
    };
    let known = Known {
        answer: &answer,
        offered: &offered,
    };
    let line = Line {
        reward: RewardRow::of(at, None),
        kind,
        form: known.lists(&[]),
        text: texts(TEXTS),
    };
    Ok(render_page(request, LINE, None, "line", &line))
}
