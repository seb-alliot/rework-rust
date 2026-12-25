//! `GET /reaction-roles/presets/{key}`: a menu ready to publish. It fills the
//! form only: the roles the server lacks are made when the menu is published.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use super::REACTION_ROLES;
use base_cache::server_language;
use base_discord::server_content::server;
use base_web::response::Failure;
use guild_core::{access::InGuild, features::sections::Sections, language};

struct Preset {
    key: &'static str,
    title: &'static str,
    button_mode: &'static str,
    /// The name of each role, and its color when it has one.
    roles: &'static [(&'static str, Option<u32>)],
}

const PRESETS: [Preset; 3] = [
    Preset {
        key: "colors",
        title: "bot.rr_preset_colors_title",
        // Discord only shows the color of the highest role: one at a time.
        button_mode: "exclusive",
        roles: &[
            ("bot.rr_preset_color_red", Some(0xe7_4c3c)),
            ("bot.rr_preset_color_orange", Some(0xe6_7e22)),
            ("bot.rr_preset_color_yellow", Some(0xf1_c40f)),
            ("bot.rr_preset_color_green", Some(0x2e_cc71)),
            ("bot.rr_preset_color_blue", Some(0x34_98db)),
            ("bot.rr_preset_color_purple", Some(0x9b_59b6)),
        ],
    },
    Preset {
        key: "pronouns",
        title: "bot.rr_preset_pronouns_title",
        button_mode: "toggle",
        roles: &[
            ("bot.rr_preset_pronoun_he", None),
            ("bot.rr_preset_pronoun_she", None),
            ("bot.rr_preset_pronoun_they", None),
            ("bot.rr_preset_pronoun_other", None),
        ],
    },
    Preset {
        key: "notifications",
        title: "bot.rr_preset_notifications_title",
        button_mode: "toggle",
        roles: &[
            ("bot.rr_preset_notif_announcements", None),
            ("bot.rr_preset_notif_events", None),
            ("bot.rr_preset_notif_giveaways", None),
            ("bot.rr_preset_notif_polls", None),
        ],
    },
];

#[derive(Deserialize)]
pub struct InPath {
    key: String,
}

/// `GET /reaction-roles/presets/{key}`, in the language of the server: its
/// members read the names of the roles.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(InPath { key }): Path<InPath>,
) -> Result<Response, Failure> {
    Sections::to_see(&engine.db, &member, REACTION_ROLES).await?;
    let not_found = |why: &str| Failure::refused(StatusCode::NOT_FOUND, &t(why));
    let Some(preset) = PRESETS.iter().find(|preset| preset.key == key) else {
        return Err(not_found("api.role_menu_preset_not_found"));
    };
    let guild_id = member.guild_id.as_str();
    // As the bot: a server Discord can't show now isn't told from an unknown one.
    let asked = server::server(guild_id).await.ok();
    let Some(server) = asked.as_deref().and_then(Option::as_ref) else {
        return Err(not_found("api.discord_server_not_found"));
    };
    let chosen = server_language::chosen(&engine, guild_id).await;
    let lang = language::spoken(guild_id, chosen.as_deref()).await;

    let options: Vec<Value> = preset
        .roles
        .iter()
        .map(|(name, color)| {
            let name = lang.get(name);
            // A role that opens rights is never offered, whatever its name.
            let existing = server
                .roles
                .iter()
                .find(|role| role.name == name && !role.managed && role.is_harmless());
            if let Some(role) = existing {
                return json!({ "label": name, "roleId": role.id });
            }
            let mut new_role = json!({ "name": name });
            if let Some(color) = color {
                new_role["color"] = json!(color);
            }
            json!({ "label": name, "roleId": "", "newRole": new_role })
        })
        .collect();
    Ok(Json(json!({
        "preset": {
            "title": lang.get(preset.title),
            "buttonMode": preset.button_mode,
            "options": options,
        },
    }))
    .into_response())
}
