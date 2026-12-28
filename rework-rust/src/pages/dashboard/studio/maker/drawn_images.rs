//! What the tools drew, put on Discord by the bot.
use runique::{
    http::request::Request as Page,
    prelude::{serde_json::Value, *},
};

use super::{PATH, page_texts::TEXTS};
use base_web::response::Failure;
use dashboard_frame::{
    communication::answers::ask_bot,
    visit::member_visit::{OwnVisit, render_page},
};
use forms_studio::{DrawnEmojis, RoleIcon};
use tools::{
    forms::htmx_forms::{accepted, refused, saying_failed, with_failure_message},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text_with},
    },
};

/// The emojis of a row, to copy in one go.
const MADE: &str = "pages/dashboard/studio/_made_emojis.html";
/// The tools that make one emoji have nothing to show; that of the icons says its mention.
const ROW_TOOL: &str = "row";
const ROLE_TOOL: &str = "role";

/// What `MADE` shows.
#[derive(Serialize)]
struct MadeEmojis {
    /// One after the other, as a message holds them.
    block: String,
    /// The places left on the server.
    free: Option<u64>,
    text: &'static Texts,
}

/// The page stays as it is, and says `said`.
fn only_saying(said: &str) -> Response {
    with_failure_message(StatusCode::NO_CONTENT.into_response(), said)
}

/// `POST /studio/emojis/add`: one after the other, as Discord refuses half of them made
/// at once; the first refusal stops them, and those made before it stay.
pub async fn add_emojis(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let back = link_to(visit.guild_id(), PATH);
    let form = match accepted::<DrawnEmojis>(&request, DrawnEmojis::NAME).await {
        Ok(form) => form,
        Err(why) => return Ok(refused(&request, why, &back).await),
    };
    let mut mentions: Vec<String> = Vec::new();
    let mut free = None;
    let mut refusal = None;
    for body in form.bodies() {
        match ask_bot(&visit, Method::POST, "/emojis", &body).await {
            Ok(answer) => {
                let mention = answer["created"]["mention"].as_str();
                mentions.extend(mention.map(str::to_string));
                free = places_left(&answer["slots"]);
            }
            Err(why) => {
                refusal = Some(why);
                break;
            }
        }
    }
    let why = match refusal {
        Some(Failure::Refused(_, said)) if !mentions.is_empty() => {
            Some(said["error"].as_str().unwrap_or_default().to_string())
        }
        Some(why) => return Ok(refused(&request, why, &back).await),
        None => None,
    };
    let block = mentions.concat();
    let said = if form.tool() == ROLE_TOOL {
        text_with("studio_emoji_done", &[("mention", &block)])
    } else {
        text_with("studio_created", &[("count", &mentions.len().to_string())])
    };
    if form.tool() != ROW_TOOL {
        return Ok(only_saying(&said));
    }
    let text = kept_texts(TEXTS);
    let made = MadeEmojis { block, free, text };
    let made = render_page(request, MADE, None, "studio", &made);
    Ok(match why {
        Some(why) => saying_failed(made, &why),
        None => with_failure_message(made, &said),
    })
}

fn places_left(slots: &Value) -> Option<u64> {
    let used = slots["staticUsed"].as_u64()?;
    Some(slots["total"].as_u64()?.saturating_sub(used))
}

/// `POST /studio/role-icon`: the bot checks who may, and puts the image on the role.
pub async fn put_on_role(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    let applied = async {
        let form = accepted::<RoleIcon>(&request, RoleIcon::NAME).await?;
        ask_bot(&visit, Method::POST, "/studio/role-icon", &form.body()).await
    };
    match applied.await {
        Ok(role) => {
            let name = role["name"].as_str().unwrap_or_default();
            let said = text_with("studio_role_done", &[("name", name)]);
            Ok(only_saying(&said))
        }
        Err(why) => {
            let back = link_to(visit.guild_id(), PATH);
            Ok(refused(&request, why, &back).await)
        }
    }
}
