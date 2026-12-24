//! What the page changes: its layout, those the member keeps, what they put aside in the
//! to-do list, a notification read, the time of the server. The bot changes its own
//! language: it writes its published panels again.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{self, Value, json},
        *,
    },
};

use super::{
    Asked, BLOCKS, BlocksPart, Opened, PutAside, Saved, TodoPart, here, kept_layouts::LayoutsPart,
    layout, texts::TEXTS,
};
use crate::{
    auth::signed_in::SignedIn,
    common::{request::JsonBody, response::Failure},
    formulaires::{
        preferences::{HomeLayout, ImportedLayout, LayoutPreset},
        server_settings::{BotLanguage, TimeZone},
    },
    guild::{
        access::Own,
        preferences::{self, layout_presets},
        timezone,
    },
    notifications,
    pages::dashboard::{
        communication::answers::{ask_bot, written_by},
        shared::{
            htmx_forms::{
                check_action, is_from_htmx, leaving_for, refused, saying, saying_failed,
                why_refused,
            },
            member_visit::{OwnVisit, Visit, render_page},
            opened_page::OpenedPage,
            route_answers::path_with,
            translated_texts::{counted, text, text_with, texts},
        },
    },
};

/// The page, under its server.
const PATH: &str = "/";
const TODO: &str = "pages/dashboard/general/_home_todo.html";
/// The id of the form the menus of the to-do list send.
pub const TODO_FORM: &str = "home-todo-change";

async fn accepted<F: RuniqueForm>(request: &Page, name: &'static str) -> Result<F, Failure> {
    match ValidationForm::try_form(request.form::<F>(name), request).await {
        Ok(form) => Ok(form.into_form()),
        Err(form) => Err(why_refused(form.forms())),
    }
}

fn own(visit: &Visit) -> Own {
    Own(visit.member.clone())
}

/// `failure`, said with the text `name` of the page.
fn said_as(name: &str, failure: Failure) -> Failure {
    let status = match failure {
        Failure::Refused(status, _) => status,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    Failure::refused(status, &text(name))
}

/// `POST /home/layout/save`: the script of the page shows it already.
pub async fn save_layout(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let opened = OpenedPage::of(&visit, &request, PATH);
    let written = async {
        let layout = accepted::<HomeLayout>(&request, HomeLayout::NAME)
            .await?
            .sent();
        let body = JsonBody(json!({ "bentoLayout": layout }));
        written_by(preferences::write(visit.engine(), own(&visit), body)).await?;
        Ok::<_, Failure>(match layout {
            Some(_) => "home_layout_saved",
            None => "home_layout_reset",
        })
    };
    Ok(match written.await {
        Ok(said) if is_from_htmx(&request.headers) => {
            saying(StatusCode::NO_CONTENT.into_response(), &text(said))
        }
        Ok(said) => opened.again(&request, &text(said)).await,
        Err(failure) => refused(&request, failure, &opened.address()).await,
    })
}

/// `POST /home/presets/save`
pub async fn keep_layout(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = async {
        let form = accepted::<LayoutPreset>(&request, LayoutPreset::NAME).await?;
        let body = JsonBody(kept(&form));
        written_by(layout_presets::create(visit.engine(), own(&visit), body)).await
    };
    let written = written.await.map(|_| text("home_preset_saved"));
    let written = written.map_err(|failure| said_as("home_preset_save_error", failure));
    layouts_again(&engine, &visit, request, written).await
}

/// `POST /home/presets/import`: the file `home.js` read.
pub async fn import_layout(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = async {
        let form = accepted::<ImportedLayout>(&request, ImportedLayout::NAME).await?;
        let body = JsonBody(kept(&form));
        written_by(layout_presets::import(visit.engine(), own(&visit), body)).await
    };
    let written = written.await.map(|_| text("home_preset_imported"));
    let written = written.map_err(|failure| said_as("home_json_import_error", failure));
    layouts_again(&engine, &visit, request, written).await
}

/// `POST /home/presets/shared/{token}`: the layout of a link, kept among the member's
/// own. It comes first in the list, where `home.js` finds it.
pub async fn import_shared(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let token = request.get_path("token").unwrap_or_default();
    let written = async {
        check_action(&request).await?;
        let member = SignedIn(visit.member.session.clone());
        let token = path_with("share_token", token)?;
        let shared = layout_presets::read_shared(visit.engine(), member, token);
        let shared = written_by(shared).await?["preset"].take();
        let name = shared["name"].as_str().unwrap_or_default().to_string();
        let description = shared["description"]
            .as_str()
            .filter(|said| !said.is_empty());
        let body = json!({
            "name": name,
            "description": description
                .map_or_else(|| text("home_imported_via_link"), str::to_string),
            "layout": shared["layout"],
        });
        let member = own(&visit);
        written_by(layout_presets::import(
            visit.engine(),
            member,
            JsonBody(body),
        ))
        .await?;
        Ok::<_, Failure>(text_with(
            "home_preset_imported_applied",
            &[("name", &name)],
        ))
    };
    let written = written.await;
    layouts_again(&engine, &visit, request, written).await
}

/// `POST /home/presets/{preset_id}/{deed}`
pub async fn act_on_layout(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = request.get_path("preset_id").unwrap_or_default();
    let (said, failed) = match request.get_path("deed").unwrap_or_default() {
        "apply" => ("home_preset_applied", "home_preset_apply_error"),
        // Said by the script, once the link is copied.
        "share" => ("", "home_share_error"),
        "delete" => ("", "home_delete_error"),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let written = async {
        check_action(&request).await?;
        let (engine, member) = (visit.engine(), own(&visit));
        let preset = path_with("preset_id", id)?;
        match failed {
            "home_preset_apply_error" => {
                written_by(layout_presets::apply(engine, member, preset)).await
            }
            "home_share_error" => written_by(layout_presets::share(engine, member, preset)).await,
            _ => written_by(layout_presets::remove(engine, member, preset)).await,
        }
    };
    let written = match written.await {
        Ok(_) if said.is_empty() => Ok(String::new()),
        Ok(_) => Ok(text(said)),
        Err(failure) => Err(said_as(failed, failure)),
    };
    layouts_again(&engine, &visit, request, written).await
}

/// What a form holds of a layout to keep.
fn kept(form: &impl RuniqueForm) -> Value {
    json!({
        "name": form.cleaned::<String>("name"),
        "description": form.cleaned::<String>("description"),
        "layout": form.cleaned::<Value>("layout"),
    })
}

/// The layouts the member keeps, once one of them is written; or why it was refused.
async fn layouts_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<String, Failure>,
) -> Result<Response, Failure> {
    let opened = OpenedPage::of(visit, &request, PATH);
    let said = match written {
        Ok(said) => said,
        Err(failure) => return Ok(refused(&request, failure, &opened.address()).await),
    };
    if !is_from_htmx(&request.headers) {
        return Ok(opened.again(&request, &said).await);
    }
    let part = LayoutsPart::read(engine, visit).await?;
    let list = render_page(request, LayoutsPart::TEMPLATE, None, "kept", &part);
    Ok(if said.is_empty() {
        list
    } else {
        saying(list, &said)
    })
}

/// `POST /home/todo/{deed}?key=&count=`: a subject or a step put aside, or all of them
/// shown again.
pub async fn put_aside(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let deed = request.get_path("deed").unwrap_or_default().to_string();
    let asked = |name: &str| {
        let value = request.get_query(name);
        value.map(|value| value.to_string()).unwrap_or_default()
    };
    let (key, count) = (asked("key"), asked("count").parse().unwrap_or_default());
    if !PutAside::default().change(&deed, &key, count) {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let opened_page = OpenedPage::of(&visit, &request, PATH);
    let written = async {
        check_action(&request).await?;
        let user_id = &visit.member.session.user_id;
        let change = |saved: Value| {
            let mut aside: PutAside = serde_json::from_value(saved).unwrap_or_default();
            aside.change(&deed, &key, count);
            json!(aside)
        };
        preferences::change_home_todo(&engine, visit.guild_id(), user_id, change).await?;
        Ok::<_, Failure>(())
    };
    if let Err(failure) = written.await {
        let failure = said_as("home_todo_save_error", failure);
        return Ok(refused(&request, failure, &opened_page.address()).await);
    }
    if !is_from_htmx(&request.headers) {
        return Ok(opened_page.again(&request, "").await);
    }
    let Some(opened) = Opened::read(&engine, &visit).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let aside = Saved::read(&engine, &visit).await?.aside;
    let (todo, summary) = opened.waiting(&engine, &visit, aside).await;
    let part = TodoPart {
        todo,
        summary,
        is_part: true,
        text: texts(TEXTS),
    };
    Ok(render_page(request, TODO, None, "home", &part))
}

/// `POST /home/notifications/{notification_id}/read?layout=`
pub async fn read_notification(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = request.get_path("notification_id").unwrap_or_default();
    let written = async {
        check_action(&request).await?;
        let read = notifications::update(
            visit.engine(),
            SignedIn(visit.member.session.clone()),
            Path(id.to_string()),
            JsonBody(json!({ "read": true })),
        );
        written_by(read).await
    };
    let written = written.await;
    block_again(&engine, &visit, request, written.map(|_| None), true).await
}

/// `POST /home/language?layout=`
pub async fn save_language(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let written = async {
        let form = accepted::<BotLanguage>(&request, BotLanguage::NAME).await?;
        // None is that of the Discord server.
        let body = json!({ "language": form.cleaned::<String>("language") });
        ask_bot(&visit, Method::PATCH, "/language", &body).await
    };
    let written = written.await.map(|answer| Some(Panels::of(&answer)));
    block_again(&engine, &visit, request, written, false).await
}

/// `POST /home/timezone`: every date of the page follows, so that it is opened again.
pub async fn save_timezone(visit: Visit, request: Page) -> Result<Response, Failure> {
    let opened = OpenedPage::of(&visit, &request, PATH);
    let written = async {
        let form = accepted::<TimeZone>(&request, TimeZone::NAME).await?;
        let body = JsonBody(json!({ "timezone": form.cleaned::<String>("timezone") }));
        written_by(timezone::write(visit.engine(), visit.member.clone(), body)).await
    };
    Ok(match written.await {
        Ok(_) => leaving_for(&request, &opened.address()),
        Err(failure) => refused(&request, failure, &opened.address()).await,
    })
}

/// What became of the panels already published, once the bot speaks another language.
struct Panels {
    said: String,
    has_failed: bool,
}

impl Panels {
    fn of(answer: &Value) -> Self {
        let count = |name: &str| answer["rerender"][name].as_i64().unwrap_or_default();
        let (failed, updated) = (count("failed"), count("updated"));
        let said = if failed > 0 {
            counted(
                failed,
                "server_locale_panels_failed_one",
                "server_locale_panels_failed",
            )
        } else if updated > 0 {
            counted(
                updated,
                "server_locale_panels_updated_one",
                "server_locale_panels_updated",
            )
        } else {
            text("server_locale_language_saved")
        };
        Self {
            said,
            has_failed: failed > 0,
        }
    }
}

/// The block the address names once it is written, with what there is to say; or why it
/// was refused. `recounts`: what is left to read has changed.
async fn block_again(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Option<Panels>, Failure>,
    recounts: bool,
) -> Result<Response, Failure> {
    let opened_page = OpenedPage::of(visit, &request, PATH);
    let panels = match written {
        Ok(panels) => panels,
        Err(failure) => return Ok(refused(&request, failure, &opened_page.address()).await),
    };
    if !is_from_htmx(&request.headers) {
        let said = panels.map(|panels| panels.said).unwrap_or_default();
        return Ok(opened_page.again(&request, &said).await);
    }
    let Some(opened) = Opened::read(engine, visit).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let items = request
        .get_query("layout")
        .map(|asked| layout::asked_for(asked));
    let asked = opened_page.asked::<Asked>();
    let blocks = opened.blocks(engine, visit, &asked, items.unwrap_or_default());
    let part = BlocksPart {
        blocks: blocks.await?,
        here: here(visit.guild_id()),
        summary: if recounts {
            let aside = Saved::read(engine, visit).await?.aside;
            Some(opened.waiting(engine, visit, aside).await.1)
        } else {
            None
        },
        text: texts(TEXTS),
    };
    let block = render_page(request, BLOCKS, Some(&opened.shell), "home", &part);
    Ok(match panels {
        Some(panels) if panels.has_failed => saying_failed(block, &panels.said),
        Some(panels) => saying(block, &panels.said),
        None => block,
    })
}
