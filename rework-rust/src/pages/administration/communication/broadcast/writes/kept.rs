//! What is taken away: a template, a picture, or a line of the history.
use runique::{http::request::Request as Page, prelude::*};

use super::shown_again;
use administration_communication::broadcast as rules;
use administration_frame::{
    visit::Visit,
    writes::{Written, done_by, same_in_address},
};
use tools::writing::translated_texts::text;

/// `POST /admin/broadcast/templates/{template_id}/remove`
pub async fn remove_template(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let template = same_in_address(&request, "template_id")?;
        let route = rules::templates::remove(visit.engine(), visit.admin(), template);
        done_by(&request, route).await?;
        Ok(text("cns_bc_template_deleted"))
    }
    .await;
    shown_again(visit, &request, written).await
}

/// `POST /admin/broadcast/pictures/{media_id}/remove`
pub async fn remove_picture(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let picture = same_in_address(&request, "media_id")?;
        let route = rules::media::remove(visit.engine(), visit.admin(), picture);
        done_by(&request, route).await?;
        Ok(text("cns_bc_image_deleted"))
    }
    .await;
    shown_again(visit, &request, written).await
}

/// `POST /admin/broadcast/announcements/{announcement_id}/cancel`: one still to go out.
pub async fn cancel(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let announcement = same_in_address(&request, "announcement_id")?;
        let route = rules::cancel(visit.engine(), visit.admin(), announcement);
        done_by(&request, route).await?;
        Ok(text("cns_bc_cancelled"))
    }
    .await;
    shown_again(visit, &request, written).await
}

/// `POST /admin/broadcast/announcements/{announcement_id}/remove`: from the history.
pub async fn remove(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let announcement = same_in_address(&request, "announcement_id")?;
        let route = rules::remove(visit.engine(), visit.admin(), announcement);
        done_by(&request, route).await?;
        Ok(text("cns_bc_entry_deleted"))
    }
    .await;
    shown_again(visit, &request, written).await
}
