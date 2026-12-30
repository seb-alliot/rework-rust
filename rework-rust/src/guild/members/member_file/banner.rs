//! `GET /members/{user_id}/banner`: asked apart by the sheet of a member, which doesn't
//! wait for it.
// Bot: members.ts.
use runique::{
    prelude::{serde_json::json, tokio::time::timeout, *},
    translation::t,
};

use super::member_profile::MEMBERS;
use base_discord::DiscordError;
use base_discord_people::identities::{account_banner, member_banner};
use base_redis::discord_people::{shown_account, shown_member};
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use entities_servers::member_profile::{Column, Entity};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::data_server,
};

const LONGEST_WAIT: Duration = Duration::from_secs(5);
const SIZE: u16 = 1024;

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path((_, user_id)): Path<(String, String)>,
) -> Result<Response, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    if !member.access.can_manage_settings()
        && Sections::of_any_module(db, &member).await?.hides(MEMBERS)
    {
        return Err(sections::closed(MEMBERS));
    }
    if !is_discord_id(&user_id) {
        let why = t("api.member_not_found_or_invalid");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    let data_id = data_server(db, guild_id).await;
    let kept = search!(Entity => GuildId eq data_id, UserId eq user_id.as_str())
        .into_select()
        .select_only()
        .column(Column::BannerUrl)
        .into_tuple::<Option<String>>()
        .one(db);
    let (account, present, kept) = tokio::join!(
        in_time(shown_account(&engine, &user_id)),
        in_time(shown_member(&engine, guild_id, &user_id)),
        kept,
    );
    let banner = present
        .and_then(|present| member_banner(guild_id, &present, SIZE))
        .or_else(|| account_banner(&account?, SIZE))
        .or(kept?.flatten());
    Ok(Json(json!({ "bannerUrl": banner })).into_response())
}

/// A slow or missing answer of Discord counts as nothing.
pub(super) async fn in_time<T>(
    asked: impl Future<Output = Result<Option<T>, DiscordError>>,
) -> Option<T> {
    timeout(LONGEST_WAIT, asked).await.ok()?.ok().flatten()
}
