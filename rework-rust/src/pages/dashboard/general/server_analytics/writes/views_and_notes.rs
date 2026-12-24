//! The saved views and the notes on the curves.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Said, answer, named, own_address};
use base::common::web::{request::JsonBody, response::Failure};
use form_shared::settings_parts::field_text;
use guild_analytics::{
    formulaires::{ChartNote, SavedView},
    kept::{annotations, saved_views},
};
use pages_core::dashboard::{
    communication::answers::written_by,
    shared::{
        answers::route_answers::path_with,
        forms::htmx_forms::{check_action, why_refused},
        page::member_visit::OwnVisit,
    },
};

/// `POST /analytics/views/save`
pub async fn save_view(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<SavedView>(SavedView::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let form = form.into_form();
            let view = json!({
                "name": form.cleaned::<String>("name"),
                "payload": form.cleaned::<Value>("payload"),
                "shared": form.cleaned::<bool>("shared"),
            });
            written_by(saved_views::save(
                visit.engine(),
                own_address(&visit),
                JsonBody(view),
            ))
            .await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let written = written.map(|_| Said::done("anx_views_saved"));
    answer(&engine, &visit, request, written).await
}

/// `POST /analytics/views/{id}/delete`
pub async fn delete_view(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match check_action(&request).await {
        Ok(()) => {
            let view = path_with("id", named(&request, "id"))?;
            written_by(saved_views::remove(
                visit.engine(),
                own_address(&visit),
                view,
            ))
            .await
        }
        Err(failure) => Err(failure),
    };
    answer(&engine, &visit, request, written.map(|_| Said::Nothing)).await
}

/// `POST /analytics/notes/add`
pub async fn add_note(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<ChartNote>(ChartNote::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let form = form.into_form();
            let note = json!({
                "dateKey": field_text(form.forms(), "date_key"),
                "label": field_text(form.forms(), "label"),
            });
            written_by(annotations::add(
                visit.engine(),
                own_address(&visit),
                JsonBody(note),
            ))
            .await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    answer(&engine, &visit, request, written.map(|_| Said::Nothing)).await
}

/// `POST /analytics/notes/{id}/delete`
pub async fn delete_note(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match check_action(&request).await {
        Ok(()) => {
            let note = path_with("id", named(&request, "id"))?;
            written_by(annotations::remove(
                visit.engine(),
                own_address(&visit),
                note,
            ))
            .await
        }
        Err(failure) => Err(failure),
    };
    answer(&engine, &visit, request, written.map(|_| Said::Nothing)).await
}
