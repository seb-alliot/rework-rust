//! `POST /members/roles/{deed}`: a role given to the members picked (`add`), or taken from
//! them (`remove`). The bot does it, and tells how many changed.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::PATH;
use base_web::response::Failure;
use dashboard_frame::{
    staff::answers::{by_bot, named, sent_form_and_values},
    visit::{member_visit::OwnVisit, opened_page::OpenedPage},
};
use guild_members::formulaires::BulkRole;
use tools::{
    forms::htmx_forms::{refused, saying_failed, with_failure_message},
    writing::translated_texts::text_with,
};

#[derive(Default, Deserialize)]
#[serde(default)]
struct Changed {
    done: i64,
    skipped: i64,
    failed: i64,
}

pub(super) async fn change_role(
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let changed: Result<Changed, Failure> = async {
        let (_, mut body) = sent_form_and_values::<BulkRole>(&request).await?;
        body.insert("action".to_string(), json!(named(&request, "deed")));
        let answer = by_bot(&visit, Method::POST, "/members/bulk-roles", body).await?;
        Ok(serde_json::from_value(answer).unwrap_or_default())
    }
    .await;
    let changed = match changed {
        Ok(changed) => changed,
        Err(failure) => {
            let address = OpenedPage::of(&visit, &request, PATH).address();
            return Ok(refused(&request, failure, &address).await);
        }
    };
    let said = text_with(
        "mb_bulk_result",
        &[
            ("done", &changed.done.to_string()),
            ("skipped", &changed.skipped.to_string()),
            ("failed", &changed.failed.to_string()),
        ],
    );
    let answer = StatusCode::NO_CONTENT.into_response();
    Ok(if changed.failed > 0 {
        saying_failed(answer, &said)
    } else {
        with_failure_message(answer, &said)
    })
}
