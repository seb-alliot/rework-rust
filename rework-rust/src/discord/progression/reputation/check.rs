//! `/rep check`: the points of a member, their rank, and what they may still give today.

use base_discord::{requests::messages::components::Component, server_content::emojis::Emojis};

use discord_shared::{
    checks::failures::Failed,
    language::said,
    screens::{
        account_picture::AccountPicture,
        panels::{PRIMARY, Panel},
    },
    sending::calls::CommandCall,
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
        picture: Some(user.picture()),
        parts: vec![
            Component::separator(true),
            Component::text(lines.join("\n")),
        ],
        footer: reputation,
    };
    call.answer(&panel.drawn(&emojis)).await
}
