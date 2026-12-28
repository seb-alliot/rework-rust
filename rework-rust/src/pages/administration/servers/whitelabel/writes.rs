//! What `/admin/whitelabel` changes. The bot starts and stops the instances, and gives
//! them their servers.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{PATH, whitelabel};
use administration_frame::{
    visit::Visit,
    writes::{
        Written, answer_of_route, done_by, done_by_bot, drawn_again, part_of_address,
        same_in_address, texts_of,
    },
};
use administration_servers::whitelabel as rules;
use base_web::request::JsonBody;
use forms_administration::{BrandServer, NewInstance};
use tools::{
    forms::htmx_forms::{accepted, sent_field},
    writing::translated_texts::{text, text_with},
};

/// What the window sends, besides the secrets.
const FIELDS: [&str; 12] = [
    "slug",
    "name",
    "discordClientId",
    "ownerId",
    "discordRedirectUri",
    "dashboardUrl",
    "apiPort",
    "brandName",
    "brandColor",
    "brandLogoUrl",
    "brandFooterText",
    "maxGuilds",
];
/// `NewInstance` leaves them out, so that nothing writes them again on the page.
const SECRETS: [&str; 2] = ["discordToken", "discordClientSecret"];

/// `POST /admin/whitelabel/brands`
pub async fn add(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let form = accepted::<NewInstance>(&request, NewInstance::NAME).await?;
        let mut body = texts_of(form.forms(), &FIELDS);
        for name in SECRETS {
            body.insert(name.to_string(), json!(sent_field(&request, name)));
        }
        let body = JsonBody(Value::Object(body));
        answer_of_route(rules::add(visit.engine(), visit.admin(), body)).await?;
        let name = sent_field(&request, "name");
        Ok(text_with("awl_instance_created", &[("name", name)]))
    }
    .await;
    shown_again(visit, &request, written).await
}

/// `POST /admin/whitelabel/{instance_id}/start`: the switch sends the name of the
/// instance.
pub async fn start(visit: Visit, request: Page) -> Response {
    turn(visit, request, "start", "awl_instance_enabled").await
}

/// `POST /admin/whitelabel/{instance_id}/stop`
pub async fn stop(visit: Visit, request: Page) -> Response {
    turn(visit, request, "stop", "awl_instance_disabled").await
}

async fn turn(visit: Visit, request: Page, action: &str, said: &str) -> Response {
    let written: Written = async {
        let path = format!("{}/{action}", bot_path(&request));
        done_by_bot(&visit, &request, Method::POST, &path, &json!({})).await?;
        let name = sent_field(&request, "name");
        Ok(text_with(said, &[("name", name)]))
    }
    .await;
    shown_again(visit, &request, written).await
}

/// `POST /admin/whitelabel/{instance_id}/remove`
pub async fn remove(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let instance = same_in_address(&request, "instance_id")?;
        let route = rules::remove(visit.engine(), visit.admin(), instance);
        done_by(&request, route).await?;
        Ok(text("awl_instance_deleted"))
    }
    .await;
    shown_again(visit, &request, written).await
}

/// `POST /admin/whitelabel/{instance_id}/servers`
pub async fn attach(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let form = accepted::<BrandServer>(&request, BrandServer::NAME).await?;
        let body = Value::Object(texts_of(form.forms(), &["guildId"]));
        let path = format!("{}/guilds", bot_path(&request));
        visit.send_to_bot(Method::POST, &path, &body).await?;
        Ok(text("awl_guild_attached"))
    }
    .await;
    shown_again(visit, &request, written).await
}

/// `POST /admin/whitelabel/{instance_id}/servers/{guild_id}/remove`
pub async fn detach(visit: Visit, request: Page) -> Response {
    let written: Written = async {
        let server = part_of_address(&request, "guild_id");
        let path = format!("{}/guilds/{server}", bot_path(&request));
        done_by_bot(&visit, &request, Method::DELETE, &path, &json!({})).await?;
        Ok(text("awl_guild_detached"))
    }
    .await;
    shown_again(visit, &request, written).await
}

fn bot_path(request: &Page) -> String {
    let instance = part_of_address(request, "instance_id");
    format!("/api/admin/whitelabel/{instance}")
}

async fn shown_again(visit: Visit, request: &Page, written: Written) -> Response {
    let draw = |visit: Visit| whitelabel(visit.asked(), visit);
    drawn_again(visit, request, PATH, written, draw).await
}
