//! `PUT /giveaways/config`: only what is sent is written, and the announcements already
//! on Discord follow.
use runique::sea_orm::ActiveValue;
use runique::{
    prelude::{
        serde_json::{Map, Value},
        *,
    },
    translation::t,
};

use super::{
    GIVEAWAYS,
    appearance::{kept_settings, usual_appearance, written_by_bot},
    draws,
    settings::{SettingsAnswer, in_force},
};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::create_or_change;
use base_scheduling::background::run_in_background;
use base_web::{request::JsonBody, response::Failure};
use entities_community_life::giveaway_config::{ActiveModel, Column};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    journal,
    network::data_server,
};

/// The texts that follow the language of the server until it writes its own.
const FOLLOW_LANGUAGE: [&str; 15] = [
    "titleTemplate",
    "descriptionTemplate",
    "footerTemplate",
    "joinButtonLabel",
    "joinButtonEmoji",
    "announceWinnersTemplate",
    "announceNoWinnerTemplate",
    "joinReplyTemplate",
    "leaveReplyTemplate",
    "deniedBlockedTemplate",
    "deniedRequiredTemplate",
    "deniedAccountAgeTemplate",
    "deniedMemberAgeTemplate",
    "deniedLevelTemplate",
    "deniedLinkedTemplate",
];

/// The usable settings as columns, a key left out staying as it is.
struct Kept(Map<String, Value>);

impl Kept {
    fn read<T: Into<runique::sea_orm::Value>>(
        &self,
        key: &str,
        value: impl FnOnce(&Value) -> Option<T>,
    ) -> ActiveValue<T> {
        self.0.get(key).and_then(value).map_or(NotSet, Set)
    }

    /// A text, `null` for the usual one.
    fn text(&self, key: &str) -> ActiveValue<Option<String>> {
        self.read(key, |kept| Some(kept.as_str().map(str::to_string)))
    }

    fn chosen(&self, key: &str) -> ActiveValue<String> {
        self.read(key, |kept| kept.as_str().map(str::to_string))
    }

    fn roles(&self, key: &str) -> ActiveValue<Option<Vec<String>>> {
        self.read(key, |kept| {
            let ids = kept.as_array()?.iter().filter_map(Value::as_str);
            Some(Some(ids.map(str::to_string).collect()))
        })
    }

    fn number(&self, key: &str) -> ActiveValue<i32> {
        self.read(key, |kept| i32::try_from(kept.as_i64()?).ok())
    }

    fn switch(&self, key: &str) -> ActiveValue<bool> {
        self.read(key, Value::as_bool)
    }

    fn columns(&self, guild_id: &str) -> ActiveModel {
        ActiveModel {
            guild_id: Set(guild_id.to_string()),
            manager_role_ids: self.roles("managerRoleIds"),
            required_role_ids: self.roles("requiredRoleIds"),
            blocked_role_ids: self.roles("blockedRoleIds"),
            min_account_age_days: self.number("minAccountAgeDays"),
            min_member_age_days: self.number("minMemberAgeDays"),
            min_level: self.number("minLevel"),
            block_linked_accounts: self.switch("blockLinkedAccounts"),
            bonus_entries: self.read("bonusEntries", |kept| Some(kept.clone())),
            clan_bonus_enabled: self.switch("clanBonusEnabled"),
            clan_bonus_weight: self.number("clanBonusWeight"),
            show_bonus_roles: self.switch("showBonusRoles"),
            default_channel_id: self.text("defaultChannelId"),
            embed_color_active: self.chosen("embedColorActive"),
            embed_color_pending: self.chosen("embedColorPending"),
            embed_color_ended: self.chosen("embedColorEnded"),
            embed_color_validated: self.chosen("embedColorValidated"),
            title_template: self.text("titleTemplate"),
            description_template: self.text("descriptionTemplate"),
            footer_template: self.text("footerTemplate"),
            thumbnail_url: self.text("thumbnailUrl"),
            image_url: self.text("imageUrl"),
            join_button_label: self.text("joinButtonLabel"),
            join_button_emoji: self.text("joinButtonEmoji"),
            join_button_style: self.chosen("joinButtonStyle"),
            announce_winners_template: self.text("announceWinnersTemplate"),
            announce_no_winner_template: self.text("announceNoWinnerTemplate"),
            join_reply_template: self.text("joinReplyTemplate"),
            leave_reply_template: self.text("leaveReplyTemplate"),
            denied_blocked_template: self.text("deniedBlockedTemplate"),
            denied_required_template: self.text("deniedRequiredTemplate"),
            denied_account_age_template: self.text("deniedAccountAgeTemplate"),
            denied_member_age_template: self.text("deniedMemberAgeTemplate"),
            denied_level_template: self.text("deniedLevelTemplate"),
            denied_linked_template: self.text("deniedLinkedTemplate"),
            ..Default::default()
        }
    }
}

/// `PUT /giveaways/config`, for the administrators.
pub async fn save(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    Sections::of(db, &member, GIVEAWAYS).await?;
    if !member.access.can_manage_settings() {
        return Err(sections::admins_only());
    }
    if !(sent.is_object() || sent.is_array()) {
        let why = t("api.request_body_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let french = in_force(&engine, guild_id).await?.french;
    let usual = usual_appearance(french);
    let mut kept = kept_settings(&sent);
    // A text emptied, or brought back to the usual one, is no choice any more.
    for key in FOLLOW_LANGUAGE {
        let text = sent.get(key).and_then(Value::as_str).map(str::trim);
        if text.is_some_and(|text| text.is_empty() || usual[key] == text) {
            kept.insert(key.to_string(), Value::Null);
        }
    }
    let columns = Kept(kept).columns(guild_id);
    create_or_change(db, columns, &[Column::GuildId]).await?;
    forget_server_at_once(&engine, guild_id).await;

    let saved = in_force(&engine, guild_id).await?;
    let config = saved.shown(guild_id);
    let details = format!(
        "Gestionnaires : {} rôle(s), participation : {} rôle(s) requis, {} rôle(s) exclu(s)",
        config.manager_role_ids.len(),
        config.required_role_ids.len(),
        config.blocked_role_ids.len()
    );
    let entry = journal::Entry {
        module: "Giveaways",
        action: "Configuration des giveaways",
        details: &details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, &member, entry).await;

    let (behind, address) = (engine.clone(), guild_id.to_string());
    run_in_background("annonces des giveaways en cours", async move {
        let data_id = data_server(&behind.db, &address).await;
        draws::refresh(&behind, &address, &data_id).await
    });
    let answer = SettingsAnswer {
        config,
        defaults: usual,
        labels: written_by_bot(french),
    };
    Ok(Json(answer).into_response())
}
