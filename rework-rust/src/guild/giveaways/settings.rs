//! `GET /giveaways/config`: who runs the draws of a server, who may enter
//! them and how they look. Saving them rewrites the announcements already
//! on Discord, which the bot does.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{Doing, appearance, enter};
use base_cache as cache;
use base_web::response::Failure;
use base_writing::format::merged;
use entities_community_life::giveaway_config::{Entity, Model};
use guild_core::access::InGuild;

/// The columns of the appearance under the names the dashboard knows. An
/// empty text is the usual one of the server's language.
fn appearance_of(settings: &Model) -> Value {
    json!({
        "embedColorActive": settings.embed_color_active,
        "embedColorPending": settings.embed_color_pending,
        "embedColorEnded": settings.embed_color_ended,
        "embedColorValidated": settings.embed_color_validated,
        "titleTemplate": settings.title_template,
        "descriptionTemplate": settings.description_template,
        "footerTemplate": settings.footer_template,
        "thumbnailUrl": settings.thumbnail_url,
        "imageUrl": settings.image_url,
        "joinButtonLabel": settings.join_button_label,
        "joinButtonEmoji": settings.join_button_emoji,
        "joinButtonStyle": settings.join_button_style,
        "announceWinnersTemplate": settings.announce_winners_template,
        "announceNoWinnerTemplate": settings.announce_no_winner_template,
        "joinReplyTemplate": settings.join_reply_template,
        "leaveReplyTemplate": settings.leave_reply_template,
        "deniedBlockedTemplate": settings.denied_blocked_template,
        "deniedRequiredTemplate": settings.denied_required_template,
        "deniedAccountAgeTemplate": settings.denied_account_age_template,
        "deniedMemberAgeTemplate": settings.denied_member_age_template,
        "deniedLevelTemplate": settings.denied_level_template,
        "deniedLinkedTemplate": settings.denied_linked_template,
    })
}

/// The settings as the dashboard reads them; those of a server that never
/// saved any are the usual ones.
fn settings_as_json(settings: Option<&Model>, guild_id: &str, french: bool) -> Value {
    let locale = appearance::language(french);
    let Some(settings) = settings else {
        return merged([
            json!({
                "guildId": guild_id,
                "locale": locale,
                "managerRoleIds": [],
                "requiredRoleIds": [],
                "blockedRoleIds": [],
                "minAccountAgeDays": 0,
                "minMemberAgeDays": 0,
                "minLevel": 0,
                "blockLinkedAccounts": false,
                "bonusEntries": [],
                "clanBonusEnabled": true,
                "clanBonusWeight": 2,
                "showBonusRoles": true,
                "defaultChannelId": null,
            }),
            Value::Object(appearance::usual_appearance(french)),
        ]);
    };
    let chosen = appearance::usable_appearance(&appearance_of(settings));
    merged([
        json!({
            "guildId": settings.guild_id,
            "locale": locale,
            "managerRoleIds": settings.manager_role_ids.as_deref().unwrap_or_default(),
            "requiredRoleIds": settings.required_role_ids.as_deref().unwrap_or_default(),
            "blockedRoleIds": settings.blocked_role_ids.as_deref().unwrap_or_default(),
            "minAccountAgeDays": settings.min_account_age_days,
            "minMemberAgeDays": settings.min_member_age_days,
            "minLevel": settings.min_level,
            "blockLinkedAccounts": settings.block_linked_accounts,
            "bonusEntries": appearance::extra_chances(&settings.bonus_entries),
            "clanBonusEnabled": settings.clan_bonus_enabled,
            "clanBonusWeight": settings.clan_bonus_weight,
            "showBonusRoles": settings.show_bonus_roles,
            "defaultChannelId": appearance::channel_id(&json!(settings.default_channel_id)),
        }),
        Value::Object(appearance::usual_appearance_with(french, &chosen)),
    ])
}

/// The settings in force on the server, and whether it speaks French. They are
/// the server's own, even inside a network.
pub(super) async fn in_force(engine: &AEngine, guild_id: &str) -> Result<(Value, bool), DbErr> {
    let (settings, chosen) = tokio::join!(
        Entity::find_by_id(guild_id.to_string()).one(&engine.db),
        cache::server_language::chosen(engine, guild_id)
    );
    // Without a choice the bot writes in English, when no interaction tells
    // Discord's language.
    let french = chosen.as_deref() == Some("fr");
    Ok((
        settings_as_json(settings?.as_ref(), guild_id, french),
        french,
    ))
}

/// `GET /giveaways/config`: `{ config, defaults, labels }`. The usual texts
/// come along so that the page can go back to them.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Reading).await?;
    let (config, french) = in_force(&engine, &member.guild_id).await?;

    Ok(Json(json!({
        "config": config,
        "defaults": appearance::usual_appearance(french),
        "labels": appearance::written_by_bot(french),
    }))
    .into_response())
}
