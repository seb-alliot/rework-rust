//! The script to paste in a Google form: it sends each answer here.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{Doing, FormInPath, enter, form_of, not_found};
use base_settings::SETTINGS;
use base_web::response::Failure;
use entities_questionnaires::recruitment_form as form;
use entities_team::api_key;
use guild_core::access::InGuild;

const SCRIPT: &str = include_str!("send_answers_to_kotbo.gs");
/// Only the hash of the key is kept: the dashboard writes the key in the
/// script while it still knows it.
const KEY_TO_FILL: &str = "YOUR_API_KEY";

/// `GET /recruitment/forms/{form_id}/script`
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(FormInPath { form_id }): Path<FormInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member, Doing::Reading).await?;
    let (name, key_id) = form_of(&data_id, &form_id)
        .select_only()
        .columns([form::Column::Name, form::Column::ApiKeyId])
        .into_tuple::<(String, Option<String>)>()
        .one(db)
        .await?
        .ok_or_else(not_found)?;
    // The answers go to the server the key was made on: it is known nowhere
    // else in a network of servers.
    let key_server = match key_id {
        Some(key_id) => {
            api_key::Entity::find_by_id(key_id)
                .select_only()
                .column(api_key::Column::GuildId)
                .into_tuple::<String>()
                .one(db)
                .await?
        }
        None => None,
    };
    let guild_id = key_server.as_deref().unwrap_or(&member.guild_id);
    let address = format!(
        "{}/api/dashboard/guilds/{guild_id}/recruitment/candidatures",
        SETTINGS.dashboard_origin
    );
    // The name last: nothing in it is then taken for another blank to fill.
    let script = SCRIPT
        .replace("__API_KEY__", KEY_TO_FILL)
        .replace("__GUILD_ID__", guild_id)
        .replace("__WEBHOOK_URL__", &address)
        .replace("__FORM_NAME__", &on_one_line(&name));
    Ok(Json(json!({ "script": script })).into_response())
}

/// `name` without what ends a line in JavaScript. It is written in a comment
/// of the script: a line break in it would start code the administrator then
/// runs with their Google account.
fn on_one_line(name: &str) -> String {
    name.chars()
        .map(|character| match character {
            '\u{2028}' | '\u{2029}' => ' ',
            character if character.is_control() => ' ',
            character => character,
        })
        .collect()
}
