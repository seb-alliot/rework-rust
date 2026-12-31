//! The ranking sites and the forum.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Then, accepted, answer, ask_route, ask_site, ordered, part, remove, segment};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::visit::member_visit::{OwnVisit, Visit};
use guild_community_site::{
    discussion::{forum::order as categories, votes::writing as votes},
    formulaires::{ForumCategoryCard, VoteSiteCard},
};
use tools::{
    forms::htmx_forms::check_action,
    writing::translated_texts::{text, text_with},
};

/// `POST /site/votes/add`
pub async fn add_vote_site(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match accepted::<VoteSiteCard>(&request, VoteSiteCard::NAME).await {
        Ok(form) => {
            let sent = JsonBody(form.body());
            ask_route(&visit, |engine, member| votes::add(engine, member, sent)).await
        }
        Err(failure) => Err(failure),
    };
    vote_site_saved(&engine, &visit, request, written).await
}

/// `POST /site/votes/{vote_site_id}/change`
pub async fn change_vote_site(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = part(&request, "vote_site_id")?;
    let written = match accepted::<VoteSiteCard>(&request, VoteSiteCard::NAME).await {
        Ok(form) => {
            let sent = JsonBody(form.body());
            ask_route(&visit, |engine, member| {
                votes::change(engine, member, id, sent)
            })
            .await
        }
        Err(failure) => Err(failure),
    };
    vote_site_saved(&engine, &visit, request, written).await
}

async fn vote_site_saved(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Value, Failure>,
) -> Result<Response, Failure> {
    let said = text("ste_votes_saved");
    answer(engine, visit, request, written, &said, Then::Closed).await
}

/// `POST /site/votes/order`: `ids`, the vote sites in their order.
pub async fn order_vote_sites(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let ids = JsonBody(ordered(&request).await?);
    let written = ask_route(&visit, |engine, member| votes::reorder(engine, member, ids)).await;
    answer(&engine, &visit, request, written, "", Then::Same).await
}

/// `POST /site/votes/{vote_site_id}/{deed}`: `on`, `off`, `secret` for a new one, or `delete`.
pub async fn settle_vote_site(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let id = part(&request, "vote_site_id")?;
    let written = match request.get_path("deed") {
        Some(deed @ ("on" | "off")) => {
            let sent = JsonBody(json!({ "enabled": deed == "on" }));
            ask_route(&visit, |engine, member| {
                votes::change(engine, member, id, sent)
            })
            .await
        }
        Some("secret") => {
            ask_route(&visit, |engine, member| {
                votes::renew_secret(engine, member, id)
            })
            .await
        }
        Some("delete") => {
            ask_route(&visit, |engine, member| votes::remove(engine, member, id)).await
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, written, "", Then::Same).await
}

/// `POST /site/forum/categories/add`
pub async fn add_category(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    save_category(&engine, &visit, request, None).await
}

/// `POST /site/forum/categories/{category_id}/change`
pub async fn change_category(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = segment(&request, "category_id");
    save_category(&engine, &visit, request, Some(id)).await
}

async fn save_category(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    edited: Option<String>,
) -> Result<Response, Failure> {
    let mut said = "ste_forum_saved";
    let written = match accepted::<ForumCategoryCard>(&request, ForumCategoryCard::NAME).await {
        Ok(form) => {
            // A new mirror starts by taking the recent threads of its channel.
            if edited.is_none() && form.is_mirror() {
                said = "ste_forum_saved_mirror";
            }
            let (method, path) = match edited {
                Some(id) => (Method::PATCH, format!("/forum/categories/{id}")),
                None => (Method::POST, "/forum/categories".to_string()),
            };
            ask_site(visit, method, &path, &form.body()).await
        }
        Err(failure) => Err(failure),
    };
    answer(engine, visit, request, written, &text(said), Then::Closed).await
}

/// `POST /site/forum/categories/order`: `ids`, the categories in their order.
pub async fn order_categories(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let ids = JsonBody(ordered(&request).await?);
    let written = ask_route(&visit, |engine, member| {
        categories::reorder(engine, member, ids)
    })
    .await;
    answer(&engine, &visit, request, written, "", Then::Same).await
}

/// `POST /site/forum/categories/{category_id}/{deed}`: `import` takes the threads of its
/// channel again; `delete`.
pub async fn settle_category(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = format!("/forum/categories/{}", segment(&request, "category_id"));
    let (written, said) = match request.get_path("deed") {
        Some("import") => {
            let path = format!("{path}/import");
            let written = ask_site(&visit, Method::POST, &path, &json!({})).await;
            let imported = written
                .as_ref()
                .ok()
                .and_then(|made| made["imported"].as_i64());
            let count = imported.unwrap_or_default().to_string();
            (
                written,
                text_with("ste_forum_imported", &[("count", &count)]),
            )
        }
        Some("delete") => (remove(&visit, &path).await, String::new()),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    answer(&engine, &visit, request, written, &said, Then::Same).await
}

/// `POST /site/forum/topics/{topic_id}/{deed}`: `pin`, `unpin`, `lock` or `unlock`.
pub async fn change_topic(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let flags = match request.get_path("deed") {
        Some(deed @ ("pin" | "unpin")) => json!({ "pinned": deed == "pin" }),
        Some(deed @ ("lock" | "unlock")) => json!({ "locked": deed == "lock" }),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let path = format!("/forum/topics/{}/flags", segment(&request, "topic_id"));
    let written = ask_site(&visit, Method::POST, &path, &flags).await;
    answer(&engine, &visit, request, written, "", Then::Same).await
}

/// `POST /site/forum/posts/{post_id}/delete`
pub async fn delete_post(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = format!("/forum/posts/{}", segment(&request, "post_id"));
    let written = remove(&visit, &path).await;
    answer(&engine, &visit, request, written, "", Then::Same).await
}
