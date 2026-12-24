//! The templates shared with the other servers.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{Then, accepted, answer, answer_alone, ask_site, remove, segment};
use base::common::web::response::Failure;
use guild_community_site::formulaires::SharedTemplate;
use pages_core::dashboard::shared::{
    forms::htmx_forms::check_action,
    page::member_visit::OwnVisit,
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
    let (path, said) = match request.get_path("deed") {
        Some("keep") => ("/templates/keep", String::new()),
        Some("undo") => ("/templates/undo", text("ste_gal_undone")),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let written = ask_site(&visit, Method::POST, path, &json!({})).await;
    answer(&engine, &visit, request, written, &said, Then::Same).await
}

/// `POST /site/templates/{template_id}/{deed}`: `apply`, `report` or `delete`.
pub async fn change_template(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = format!("/templates/{}", segment(&request, "template_id"));
    let (written, said, then) = match request.get_path("deed") {
        Some("apply") => {
            let path = format!("{path}/apply");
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
            let path = format!("{path}/report");
            let written = ask_site(&visit, Method::POST, &path, &json!({})).await;
            let written = written.map(|_| text("ste_gal_reported"));
            return Ok(answer_alone(&visit, &request, written).await);
        }
        Some("delete") => (remove(&visit, &path).await, String::new(), Then::Same),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, written, &said, then).await
}
