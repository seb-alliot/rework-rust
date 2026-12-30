//! `/rep check`: the points of a member, their rank, and what they may still give today.
use twilight_model::user::User;

use base_discord::{requests::messages::components::Component, server_content::emojis::Emojis};
use base_discord_people::identities::{IMAGES, image_format, usual_avatar};
use discord_shared::{
    calls::CommandCall,
    failures::Failed,
    language::said,
    panels::{PRIMARY, Panel},
};
use guild_reputation::standings;

pub async fn check(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    let lang = call.lang;
    let target = call.member("membre");
    let user = target.map_or(&call.user, |target| target.user);
    let user_id = user.id.to_string();
    let standing = standings::of_member(&call.engine, guild_id, &user_id).await?;

    let emojis = Emojis::of_discord().await;
    let arrow = emojis.draw(":arrow:");
    let (total, rank) = (said(lang, "b2_rep_total"), said(lang, "b2_rep_rank"));
    let left = said(lang, "b2_rep_votes_left");
    let lines = [
        format!("{arrow} **{total}** · **{}** rep", standing.points),
        format!("{arrow} **{rank}** · #{}", standing.rank),
        format!(
            "{arrow} **{left}** · {}/{}",
            standing.votes_left, standing.daily_limit
        ),
    ];
    let reputation = said(lang, "b2_rep_reputation");
    let panel = Panel {
        color: PRIMARY,
        title: format!("{} {reputation} · <@{user_id}>", emojis.draw(":star:")),
        picture: Some(picture_of(user, &user_id)),
        parts: vec![
            Component::separator(true),
            Component::text(lines.join("\n")),
        ],
        footer: reputation,
    };
    call.answer(&panel.drawn(&emojis)).await
}

/// The picture of the account, not the one chosen for the server.
fn picture_of(user: &User, user_id: &str) -> String {
    let Some(hash) = &user.avatar else {
        return usual_avatar(user_id);
    };
    let hash = hash.to_string();
    let kind = image_format(&hash);
    format!("{IMAGES}/avatars/{user_id}/{hash}.{kind}")
}
