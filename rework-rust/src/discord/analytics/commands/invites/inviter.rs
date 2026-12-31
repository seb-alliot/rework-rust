//! `/invites stats`: who a member brought, and who of them stayed.
use runique::prelude::*;

use base_discord::requests::messages::{Embed, Message};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::{account_picture::AccountPicture, panels::PRIMARY},
    sending::calls::CommandCall,
};
use entities_measures::member_invite::{Column, Entity};

const LATEST_SHOWN: u64 = 5;

pub async fn stats(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    call.answer_later().await?;
    let (db, lang) = (&call.engine.db, call.lang);
    let target = call.member("membre");
    let user = target.map_or(&call.user, |target| target.user);
    let user_id = user.id.to_string();
    let named = [("user", user.name.as_str())];

    let (joined, left) = search!(Entity => GuildId eq guild_id, InviterId eq user_id.as_str())
        .into_select()
        .select_only()
        .column_as(Column::Id.count(), "joined")
        .column_as(Column::LeftAt.count(), "gone")
        .into_tuple::<(i64, i64)>()
        .one(db)
        .await?
        .unwrap_or_default();
    if joined == 0 {
        let none = if user_id == call.user_id {
            said(lang, "b5_invites_none_self")
        } else {
            said_with(lang, "b5_invites_none_other", &named)
        };
        return call.edit_answer(&Message::text(none)).await;
    }

    let stayed = joined - left;
    // Rounded to the nearest, up from a half.
    let retention = (200 * stayed + joined) / (2 * joined);
    let field = |name: &str, value: String, is_beside: bool| {
        let name = said(lang, &format!("b5_invites_field_{name}"));
        (name, value, is_beside)
    };
    let embed = Embed {
        title: said_with(lang, "b5_invites_title", &named),
        color: PRIMARY,
        thumbnail: Some(user.picture()),
        fields: vec![
            field("total", joined.to_string(), true),
            field("active", stayed.to_string(), true),
            field("lost", left.to_string(), true),
            field("retention", format!("{retention}%"), false),
            field("recent", latest(call, guild_id, &user_id).await?, false),
        ],
        footer: Some(said_with(
            lang,
            "b5_invites_footer",
            &[("user", &call.user.name)],
        )),
        ..Embed::default()
    };
    call.edit_answer(&Message::embed(embed)).await
}

/// The last ones who came, a line each.
async fn latest(call: &CommandCall, guild_id: &str, inviter_id: &str) -> Result<String, DbErr> {
    let latest = search!(Entity =>
        GuildId eq guild_id, InviterId eq inviter_id, desc JoinedAt)
    .limit(LATEST_SHOWN)
    .all(&call.engine.db)
    .await?;
    let lines: Vec<String> = latest
        .iter()
        .map(|join| {
            let status = if join.left_at.is_some() {
                "b5_invites_status_left"
            } else {
                "b5_invites_status_present"
            };
            let joined_at = join.joined_at.and_utc().timestamp();
            let status = said(call.lang, status);
            format!("• <@{}> (<t:{joined_at}:d>) - {status}", join.user_id)
        })
        .collect();
    Ok(lines.join("\n"))
}
