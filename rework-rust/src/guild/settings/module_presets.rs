//! `POST /api/dashboard/guilds/{guild_id}/presets`: a ready-made set, which turns some
//! modules on, keeps the staff's commands to the staff and opens the dashboard to it.
use runique::sea_orm::TransactionTrait;
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use base_bot::told::after_write::{MODULES_SWITCHED, tell_bot_about};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::read_column;
use base_discord::{
    rights::permissions::{
        ADMINISTRATOR, BAN_MEMBERS, KICK_MEMBERS, MANAGE_MESSAGES, MODERATE_MEMBERS,
    },
    server_content::server::{self, Role},
};
use base_web::{request::JsonBody, response::Failure};
use entities_servers::guild;
use forms_command_access::rules::{self, Rule};
use forms_management_center::{Rights, replace_roles_in};
use guild_core::{
    access::InGuild,
    features::{self, sections},
    journal,
    modules::is_restricted,
    save,
};

/// A set, and the modules it turns on or off.
struct Preset {
    key: &'static str,
    label: &'static str,
    code_police: bool,
    nicknames: bool,
    /// Whether the sanctions follow to the other servers.
    shared_sanctions: bool,
    translation: bool,
}

const PRESETS: [Preset; 3] = [
    Preset {
        key: "general",
        label: "Communauté générale",
        code_police: false,
        nicknames: true,
        shared_sanctions: false,
        translation: true,
    },
    Preset {
        key: "gaming",
        label: "Gaming/Esport",
        code_police: true,
        nicknames: true,
        shared_sanctions: true,
        translation: true,
    },
    Preset {
        key: "dev",
        label: "Dev/Tech",
        code_police: false,
        nicknames: false,
        shared_sanctions: false,
        translation: false,
    },
];

/// The commands kept to the administrators, then to the moderators.
const OF_ADMINS: [&str; 3] = ["setup", "config", "admin"];
const OF_MODERATORS: [&str; 2] = ["sanction", "journal"];

/// Any of these makes a role one of the moderators'.
const MODERATING: [u128; 4] = [MODERATE_MEMBERS, MANAGE_MESSAGES, KICK_MEMBERS, BAN_MEMBERS];

/// The sections the moderators only read.
const ONLY_READ: [&str; 3] = ["settings", "commands", "discipline"];

const EVERYTHING: Rights = [true; 4];

pub async fn apply_sent(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let key = body["presetKey"].as_str().unwrap_or_default().trim();
    apply(&engine, &member, key).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// Applies the set `key`, and writes it in the journal.
pub async fn apply(engine: &AEngine, member: &InGuild, key: &str) -> Result<(), Failure> {
    if !member.access.can_manage_settings() {
        return Err(sections::admins_only());
    }
    let Some(preset) = PRESETS.iter().find(|preset| preset.key == key) else {
        let why = t("api.module_preset_unknown");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    let unknown = || Failure::refused(StatusCode::NOT_FOUND, &t("api.guild_not_found"));
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let server = server::read_again(guild_id).await?;
    let server = (*server).as_ref().ok_or_else(unknown)?;
    // Creates the lines the server misses.
    let (_, lines, _) = features::of_server_named(db, guild_id)
        .await?
        .ok_or_else(unknown)?;
    let moderator_role = read_column::<guild::Entity, Option<String>>(
        db,
        guild::Column::ModeratorRoleId,
        (guild::Column::Id, guild_id),
    )
    .await?
    .flatten()
    .filter(|role| !role.is_empty());

    let ids = |is_one: &dyn Fn(&Role) -> bool| -> Vec<String> {
        let held = server.roles.iter().filter(|role| !role.managed);
        let found = held.filter(|role| is_one(role));
        found.map(|role| role.id.clone()).collect()
    };
    let admins = ids(&|role| role.grants(ADMINISTRATOR));
    let moderators = ids(&|role| MODERATING.iter().any(|needed| role.grants(*needed)));

    let user_id = member.session.user_id.as_str();
    let of_moderators = moderator_role.map_or_else(|| moderators.clone(), |role| vec![role]);
    let commands: Vec<Rule> = OF_ADMINS
        .iter()
        .map(|command| kept_to(command, &admins, user_id))
        .chain(
            OF_MODERATORS
                .iter()
                .map(|command| kept_to(command, &of_moderators, user_id)),
        )
        .collect();

    let (admins, moderators) = (&admins, &moderators);
    let opened: Vec<&features::Feature> = lines
        .iter()
        .filter(|line| !is_restricted(&line.key))
        .collect();
    let section_ids = opened.iter().map(|line| line.id.clone()).collect();
    let ruled = opened.iter().flat_map(|line| {
        let moderating: Rights = [true, !ONLY_READ.contains(&line.key.as_str()), false, false];
        let of_admins = admins.iter().map(|role| (role, EVERYTHING));
        let of_moderators = moderators
            .iter()
            .filter(move |role| !admins.contains(role))
            .map(move |role| (role, moderating));
        of_admins
            .chain(of_moderators)
            .map(move |(role, rights)| (line.id.clone(), role.clone(), rights))
    });

    let section_rules: Vec<_> = ruled.collect();

    let transaction = db.begin().await?;
    replace_roles_in(
        &transaction,
        guild_id,
        section_ids,
        section_rules.into_iter(),
    )
    .await?;
    save(&transaction, guild_id, preset.columns()).await?;
    features::switch(&transaction, guild_id, &preset.modules()).await?;
    rules::save(&transaction, guild_id, &commands).await?;
    transaction.commit().await?;

    forget_server_at_once(engine, guild_id).await;
    tell_bot_about(guild_id, MODULES_SWITCHED, json!({ "turnedOn": false }));
    let details = format!("Preset appliqué : {}.", preset.label);
    journal::note_by_hand(db, member, "Dashboard", "Application preset", &details).await;
    Ok(())
}

/// The rule of a command kept to `roles`, or to whoever applies the set without any.
fn kept_to(command: &str, roles: &[String], user_id: &str) -> Rule {
    let mut rule = Rule::open(command);
    if roles.is_empty() {
        rule.allowed_user_ids = vec![user_id.to_string()];
    } else {
        rule.allowed_role_ids = roles.to_vec();
    }
    rule
}

impl Preset {
    fn columns(&self) -> guild::ActiveModel {
        guild::ActiveModel {
            code_police_enabled: Set(self.code_police),
            auto_nickname_moderation_enabled: Set(self.nicknames),
            sanction_sync_enabled: Set(self.shared_sanctions),
            translation_enabled: Set(self.translation),
            ..Default::default()
        }
    }

    /// Their lines decide whether they run: the columns alone would change nothing.
    fn modules(&self) -> [(&'static str, bool); 3] {
        [
            ("codepolice", self.code_police),
            ("nickname_moderation", self.nicknames),
            ("translation", self.translation),
        ]
    }
}
