//! What `/admin/feature-pages` writes.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Asked, PATH, address, feature_pages};
use administration_communication::feature_pages as pages;
use administration_frame::{
    visit::Visit,
    writes::{Written, answer_of_route, done_by, drawn_again, same_in_address},
};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::economy::page_writes::sent_form_values;
use forms_administration::WebsitePageContent;
use tools::{
    forms::htmx_forms::moved_to,
    writing::translated_texts::{number, text, text_with},
};

/// `POST /admin/feature-pages/import`
pub async fn import(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let route = pages::import(visit.engine(), visit.admin());
        let done = done_by(&request, route).await?;
        let count = |name: &str| done[name].as_i64().unwrap_or_default();
        let (created, published) = (count("created"), count("published"));
        if created == 0 {
            return Ok(text("afp_all_have_page"));
        }
        let counts = [
            ("created", number(created)),
            ("published", number(published)),
        ];
        let counts = counts
            .each_ref()
            .map(|(name, count)| (*name, count.as_str()));
        Ok(text_with("afp_imported", &counts))
    }
    .await;
    shown_again(visit, &request, written).await
}

/// `POST /admin/feature-pages/save`: the page made is the one opened from then on.
pub async fn add(visit: Visit, request: Page) -> Response {
    let made: Result<_, Failure> = async {
        let body = sent_page(&request).await?;
        let is_published = body["published"] == true;
        let route = pages::add(visit.engine(), visit.admin(), JsonBody(body));
        let answer = answer_of_route(route).await?;
        let id = answer["page"]["id"].as_str().unwrap_or_default();
        Ok((id.to_string(), said_once_saved(is_published)))
    }
    .await;
    let (open, written) = match made {
        Ok((id, said)) => (id, Ok(said)),
        Err(failure) => (String::new(), Err(failure)),
    };
    let there = address(&open);
    let draw = |visit: Visit| async move {
        let page = feature_pages(Query(Asked { open }), visit).await;
        moved_to(page, &there)
    };
    drawn_again(visit, &request, PATH, written, draw).await
}

/// `POST /admin/feature-pages/{page_id}/save`
pub async fn edit(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let body = sent_page(&request).await?;
        let is_published = body["published"] == true;
        let page = same_in_address(&request, "page_id")?;
        let route = pages::edit(visit.engine(), visit.admin(), page, JsonBody(body));
        answer_of_route(route).await?;
        Ok(said_once_saved(is_published))
    }
    .await;
    shown_again(visit, &request, written).await
}

/// `POST /admin/feature-pages/{page_id}/remove`
pub async fn remove(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let page = same_in_address(&request, "page_id")?;
        let route = pages::remove(visit.engine(), visit.admin(), page);
        done_by(&request, route).await?;
        Ok(text("afp_page_deleted"))
    }
    .await;
    shown_again(visit, &request, written).await
}

async fn sent_page(request: &Page) -> Result<Value, Failure> {
    let mut body = sent_form_values::<WebsitePageContent>(request).await?;
    let modules = body["modules"].as_str().unwrap_or_default();
    let modules: Vec<&str> = modules
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .collect();
    body["modules"] = json!(modules);
    Ok(body)
}

fn said_once_saved(is_published: bool) -> String {
    text(if !is_published {
        "afp_draft_saved"
    } else if pages::site_build::is_configured() {
        "afp_saved_rebuilding"
    } else {
        "afp_saved_next_deploy"
    })
}

async fn shown_again(visit: Visit, request: &Page, written: Written) -> Response {
    let draw = |visit: Visit| feature_pages(visit.asked(), visit);
    drawn_again(visit, request, PATH, written, draw).await
}
