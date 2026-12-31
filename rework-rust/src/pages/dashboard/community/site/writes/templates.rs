//! The templates shared with the other servers.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{Then, accepted, answer, answer_alone, ask_route, ask_site, part, segment};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::OwnVisit;
use guild_community_site::{content::templates::writing, formulaires::SharedTemplate};
use tools::{
    forms::htmx_forms::check_action,
    writing::translated_texts::{text, text_with},
};

/// `POST /site/templates/share`
pub async fn share_template(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match accepted::<SharedTemplate>(&request, SharedTemplate::NAME).await {
        Ok(form) => ask_site(&visit, Method::POST, "/templates", &form.body()).await,
        Err(failure) => Err(failure),
    };
    let said = text("ste_gal_shared");
    answer(&engine, &visit, request, written, &said, Then::Gallery).await
}

/// `POST /site/templates/applied/{deed}`: `keep` the template applied last, or `undo` it.
pub async fn settle_template(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let (written, said) = match request.get_path("deed") {
        Some("keep") => (ask_route(&visit, writing::keep).await, String::new()),
        Some("undo") => (
            ask_route(&visit, writing::undo).await,
            text("ste_gal_undone"),
        ),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, written, &said, Then::Same).await
}

/// `POST /site/templates/{template_id}/{deed}`: `apply`, `report` or `delete`.
pub async fn change_template(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = part(&request, "template_id")?;
    let (written, said, then) = match request.get_path("deed") {
        Some("apply") => {
            let path = format!("/templates/{}/apply", segment(&request, "template_id"));
            let written = ask_site(&visit, Method::POST, &path, &json!({})).await;
            let pages = written
                .as_ref()
                .ok()
                .and_then(|made| made["pages"].as_i64());
            let count = pages.unwrap_or_default().to_string();
            let said = text_with("ste_gal_applied", &[("count", &count)]);
            (written, said, Then::Closed)
        }
        Some("report") => {
            let written =
                ask_route(&visit, |engine, member| writing::report(engine, member, id)).await;
            let written = written.map(|_| text("ste_gal_reported"));
            return Ok(answer_alone(&visit, &request, written).await);
        }
        Some("delete") => {
            let removed = ask_route(&visit, |engine, member| writing::remove(engine, member, id));
            (removed.await, String::new(), Then::Same)
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, written, &said, then).await
}
