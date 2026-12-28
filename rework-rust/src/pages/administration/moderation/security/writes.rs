//! What `/admin/security` changes. The bot keeps the accounts kept out in memory: it adds
//! and removes them.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::json, *},
};

use super::{PATH, security};
use administration_frame::{
    visit::Visit,
    writes::{
        Written, answer_of_route, done_by, done_by_bot, drawn_again, part_of_address,
        same_in_address,
    },
};
use administration_moderation::accounts;
use base_web::request::JsonBody;
use form_shared::settings_parts::field_text;
use forms_administration::{GlobalAdmin, GlobalBan};
use tools::{
    forms::htmx_forms::{accepted, sent_field},
    writing::translated_texts::{text, text_with},
};

const API: &str = "/api/admin/blacklist";

/// `POST /admin/security/admins`
pub async fn add_admin(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let form = accepted::<GlobalAdmin>(&request, GlobalAdmin::NAME).await?;
        let body = json!({ "userId": field_text(form.forms(), "userId") });
        let route = accounts::add_admin(visit.engine(), visit.admin(), JsonBody(body));
        answer_of_route(route).await?;
        Ok(text("asec_admin_added"))
    }
    .await;
    drawn_again(visit, &request, PATH, written, security).await
}

/// `POST /admin/security/admins/{user_id}/remove`: the button sends their name.
pub async fn remove_admin(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let user = same_in_address(&request, "user_id")?;
        let route = accounts::remove_admin(visit.engine(), visit.admin(), user);
        done_by(&request, route).await?;
        let name = sent_field(&request, "name");
        Ok(text_with("asec_access_revoked", &[("name", name)]))
    }
    .await;
    drawn_again(visit, &request, PATH, written, security).await
}

/// `POST /admin/security/bans`
pub async fn ban(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let form = accepted::<GlobalBan>(&request, GlobalBan::NAME).await?;
        let body = json!({
            "userId": field_text(form.forms(), "userId"),
            "reason": field_text(form.forms(), "reason"),
        });
        visit.send_to_bot(Method::POST, API, &body).await?;
        Ok(text("asec_blacklist_added"))
    }
    .await;
    drawn_again(visit, &request, PATH, written, security).await
}

/// `POST /admin/security/bans/{user_id}/remove`
pub async fn unban(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let user = part_of_address(&request, "user_id");
        let path = format!("{API}/{user}");
        done_by_bot(&visit, &request, Method::DELETE, &path, &json!({})).await?;
        Ok(text("asec_blacklist_removed"))
    }
    .await;
    drawn_again(visit, &request, PATH, written, security).await
}
