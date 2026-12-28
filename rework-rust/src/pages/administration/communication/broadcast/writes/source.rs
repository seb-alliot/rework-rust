//! The channel the servers follow, one for each language.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use crate::broadcast::{
    PATH,
    followed::{Counted, Followed},
    read_all, show,
};
use administration_frame::{visit::Visit, writes::drawn_again};
use base_web::response::Failure;
use dashboard_frame::economy::page_writes::sent_form_values;
use forms_administration::BroadcastSource;
use tools::writing::translated_texts::text;

const SOURCE: &str = "/api/admin/broadcast/source";

/// What is said of the source, and of the servers that follow it.
type Sourced = Result<(String, Followed), Failure>;

/// `POST /admin/broadcast/sources/{lang}/save`
pub async fn save_source(visit: Visit, request: Page) -> Response {
    let sourced: Sourced = async {
        let mut body = sent_form_values::<BroadcastSource>(&request).await?;
        let lang = request.get_path("lang").unwrap_or_default();
        body["lang"] = json!(lang);
        let answer = visit.send_to_bot(Method::PUT, SOURCE, &body).await?;
        let Some(counted) = Counted::read(&answer["subscribeSummary"]) else {
            return Ok((text("cns_bc_source_saved"), Followed::before()));
        };
        let said = if lang == "fr" && counted.total > 0 {
            counted.told("cns_bc_subscribe_all_done")
        } else {
            text("cns_bc_source_saved")
        };
        Ok((said, Followed::now(counted)))
    }
    .await;
    sourced_again(visit, &request, sourced).await
}

/// `POST /admin/broadcast/sources/{lang}/clear`
pub async fn clear_source(visit: Visit, request: Page) -> Response {
    let sourced: Sourced = async {
        // The button sends the form of the source, whose fields don't matter.
        sent_form_values::<BroadcastSource>(&request).await?;
        let lang = request.get_path("lang").unwrap_or_default();
        let body = json!({ "guildId": null, "channelId": null, "lang": lang });
        visit.send_to_bot(Method::PUT, SOURCE, &body).await?;
        let followed = if lang == "fr" {
            Followed::default()
        } else {
            Followed::before()
        };
        Ok((text("cns_bc_source_removed"), followed))
    }
    .await;
    sourced_again(visit, &request, sourced).await
}

/// `POST /admin/broadcast/sources/follow`: every server follows the source.
pub async fn follow_all(visit: Visit, request: Page) -> Response {
    let sourced: Sourced = async {
        sent_form_values::<BroadcastSource>(&request).await?;
        let path = format!("{SOURCE}/subscribe-all");
        let answer = visit.send_to_bot(Method::POST, &path, &json!({})).await?;
        let Some(counted) = Counted::read(&answer) else {
            return Ok((String::new(), Followed::before()));
        };
        let said = counted.told("cns_bc_subscribe_all_done");
        Ok((said, Followed::now(counted)))
    }
    .await;
    sourced_again(visit, &request, sourced).await
}

async fn sourced_again(visit: Visit, request: &Page, sourced: Sourced) -> Response {
    let (written, followed) = match sourced {
        Ok((said, followed)) => (Ok(said), followed),
        Err(failure) => (Err(failure), Followed::before()),
    };
    let draw = |visit: Visit| async move {
        let answers = read_all(&visit).await;
        let Query(asked) = visit.asked();
        show(asked, visit, answers, followed).await
    };
    drawn_again(visit, request, PATH, written, draw).await
}
