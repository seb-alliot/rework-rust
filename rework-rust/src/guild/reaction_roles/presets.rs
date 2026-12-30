//! `GET /reaction-roles/presets/{key}`: a menu ready to publish. It fills the
//! form only: the roles the server lacks are made when the menu is published.
use std::borrow::Cow;

use runique::{prelude::*, translation::t};

use super::REACTION_ROLES;
use base_discord::server_content::server;
use base_redis::server_language;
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

#[derive(Serialize)]
struct PresetAnswer<'a> {
    preset: ShownPreset<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownPreset<'a> {
    title: Cow<'a, str>,
    button_mode: &'static str,
    options: Vec<ShownOption<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownOption<'a> {
    label: Cow<'a, str>,
    /// Empty for a role the server lacks.
    role_id: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    new_role: Option<NewRole<'a>>,
}

#[derive(Serialize)]
struct NewRole<'a> {
    name: Cow<'a, str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    color: Option<u32>,
}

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
    let (asked, chosen) = tokio::join!(
        server::server(guild_id),
        server_language::chosen(&engine, guild_id),
    );
    let asked = asked.ok();
    let Some(server) = asked.as_deref().and_then(Option::as_ref) else {
        return Err(not_found("api.discord_server_not_found"));
    };
    let lang = language::spoken(guild_id, chosen.as_deref()).await;

    let options = preset
        .roles
        .iter()
        .map(|&(name, color)| {
            let label = lang.get(name);
            // A role that opens rights is never offered, whatever its name.
            let existing = server
                .roles
                .iter()
                .find(|role| role.name == label && !role.managed && role.is_harmless());
            let new_role = existing.is_none().then(|| NewRole {
                name: label.clone(),
                color,
            });
            ShownOption {
                label,
                role_id: existing.map_or("", |role| &role.id),
                new_role,
            }
        })
        .collect();
    let preset = ShownPreset {
        title: lang.get(preset.title),
        button_mode: preset.button_mode,
        options,
    };
    Ok(Json(PresetAnswer { preset }).into_response())
}
