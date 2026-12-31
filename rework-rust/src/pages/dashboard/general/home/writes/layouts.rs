//! The layout of the page, and those the member keeps.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{PATH, accepted, failure_with_text, own_address};
use crate::kept_layouts::LayoutsPart;
use base_auth::signed_in::SignedIn;
use base_web::{
    request::{InAddress, JsonBody},
    response::Failure,
};
use dashboard_frame::{
    communication::answers::written_by,
    visit::{
        member_visit::{OwnVisit, Visit, render_page},
        opened_page::OpenedPage,
    },
};
use guild_bot_language::panels::Report;
use guild_preferences::{
    self as preferences,
    formulaires::{HomeLayout, ImportedLayout, LayoutPreset},
    layout_presets,
};
use tools::{
    answers::route_answers::path_with,
    forms::htmx_forms::{check_action, is_from_htmx, refused, with_failure_message},
    writing::translated_texts::{counted, text, text_with},
};

/// `POST /home/layout/save`: the script of the page shows it already.
pub async fn save_layout(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let opened = OpenedPage::of(&visit, &request, PATH);
    let written = async {
        let layout = accepted::<HomeLayout>(&request, HomeLayout::NAME)
            .await?
            .sent();
        let body = JsonBody(json!({ "bentoLayout": layout }));
        written_by(preferences::save_preferences(
            visit.engine(),
            own_address(&visit),
            body,
        ))
        .await?;
        Ok::<_, Failure>(match layout {
            Some(_) => "home_layout_saved",
            None => "home_layout_reset",
        })
    };
    Ok(match written.await {
        Ok(said) if is_from_htmx(&request.headers) => {
            with_failure_message(StatusCode::NO_CONTENT.into_response(), &text(said))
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
        let body = JsonBody(layout_from_form(&form));
        written_by(layout_presets::create(
            visit.engine(),
            own_address(&visit),
            body,
        ))
        .await
    };
    let written = written.await.map(|_| text("home_preset_saved"));
    let written = written.map_err(|failure| failure_with_text("home_preset_save_error", &failure));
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
        let body = JsonBody(layout_from_form(&form));
        written_by(layout_presets::import(
            visit.engine(),
            own_address(&visit),
            body,
        ))
        .await
    };
    let written = written.await.map(|_| text("home_preset_imported"));
    let written = written.map_err(|failure| failure_with_text("home_json_import_error", &failure));
    layouts_again(&engine, &visit, request, written).await
}

/// `POST /home/presets/shared/{token}`: the layout of a link, kept among the member's
/// own. It comes first in the list, where `home.js` finds it.
pub async fn import_shared(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let token = request.part("token");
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
        let member = own_address(&visit);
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
    let id = request.part("preset_id");
    let (said, failed) = match request.part("deed") {
        "apply" => ("home_preset_applied", "home_preset_apply_error"),
        // Said by the script, once the link is copied.
        "share" => ("", "home_share_error"),
        "delete" => ("", "home_delete_error"),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let written = async {
        check_action(&request).await?;
        let (engine, member) = (visit.engine(), own_address(&visit));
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
        Err(failure) => Err(failure_with_text(failed, &failure)),
    };
    layouts_again(&engine, &visit, request, written).await
}

/// What a form holds of a layout to keep.
fn layout_from_form(form: &impl RuniqueForm) -> Value {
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
        with_failure_message(list, &said)
    })
}

/// What became of the panels already published, once the bot speaks another language.
pub(super) struct Panels {
    pub(super) said: String,
    pub(super) has_failed: bool,
}

impl Panels {
    /// `None` when the language is the same as before.
    pub(super) fn of(report: Option<&Report>) -> Self {
        let count = |of: fn(&Report) -> usize| {
            let panels = report.map_or(0, of);
            i64::try_from(panels).unwrap_or(i64::MAX)
        };
        let (failed, updated) = (count(Report::failed), count(Report::written));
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
