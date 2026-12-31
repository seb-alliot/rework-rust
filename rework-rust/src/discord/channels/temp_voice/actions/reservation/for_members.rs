//! Reserving the channel for members by name, for who has none of the roles.
use runique::prelude::tracing;

use base_discord::{
    requests::a_few_at_once,
    server_content::server::{self, Member},
};
use guild_temp_voice::acting::Action;

use super::{close_to_others, stop_without_role};
use crate::{
    actions::{Begun, Stop, begin},
    channel::{
        OnDiscord,
        trusting::{let_in, offered_to_member},
    },
    clicks::click::Click,
    panel::icons::LOCK,
    texts::{panel, panel_with},
};

const MOST_AT_ONCE: usize = 5;

pub async fn chosen(click: &mut Click<'_>, member_ids: &[String]) -> Result<(), Stop> {
    let lang = click.around.lang;
    if member_ids.is_empty() {
        return Err(Stop::Told(panel(lang, "err_nobody_selected_reserve")));
    }
    let members = read(&click.around.guild_id, member_ids).await;
    let written = write(click, &members).await;
    click.refresh_after(&written);
    let let_in = written?;

    let refused = member_ids.len() - let_in.len();
    let rest = match refused {
        0 => String::new(),
        1 => counted(click, "reserve_refused_one", refused),
        _ => counted(click, "reserve_refused_many", refused),
    };
    let name = if let_in.len() > 1 {
        "reserved_members_many"
    } else {
        "reserved_members_one"
    };
    let (count, names) = (let_in.len().to_string(), let_in.join(", "));
    let values = [
        ("count", count.as_str()),
        ("names", names.as_str()),
        ("rest", rest.as_str()),
    ];
    let text = panel_with(lang, name, &values);
    click.answers.tell(click.icons.before(LOCK, &text)).await;
    Ok(())
}

fn counted(click: &Click<'_>, name: &str, count: usize) -> String {
    panel_with(click.around.lang, name, &[("count", &count.to_string())])
}

/// Those found, in the order they were chosen, without the bots: banned later, one could no
/// longer remove the channel.
async fn read(guild_id: &str, member_ids: &[String]) -> Vec<Member> {
    let asked = member_ids.iter().map(|id| {
        let (guild_id, id) = (guild_id.to_string(), id.clone());
        async move { server::ask_member(&guild_id, &id).await }
    });
    let read = a_few_at_once(MOST_AT_ONCE, asked.collect()).await;
    let found = read.into_iter().filter_map(|member| {
        let member = member.inspect_err(|error| {
            tracing::warn!(%error, guild_id, "membre de la réservation vocale illisible");
        });
        member.ok()?.filter(|member| !member.user.bot)
    });
    let mut members: Vec<Member> = found.collect();
    members.sort_by_key(|member| member_ids.iter().position(|id| id == member.id()));
    members
}

/// Gives the names of those let in. The channel only closes once someone is.
async fn write(click: &mut Click<'_>, members: &[Member]) -> Result<Vec<String>, Stop> {
    let Begun {
        mut channel,
        turn: _turn,
    } = begin(click, Action::Reserve).await?;
    stop_without_role(click)?;
    let mut names = Vec::new();
    for member in members {
        if is_let_in(click, &mut channel, member).await {
            names.push(member.shown_name().to_string());
        }
    }
    if names.is_empty() {
        return Err(Stop::Told(panel(click.around.lang, "err_nobody_allowed")));
    }
    let acting_id = Some(click.call.user_id.as_str());
    close_to_others(&click.around, &click.open, &mut channel, true, acting_id).await?;
    Ok(names)
}

async fn is_let_in(click: &Click<'_>, channel: &mut OnDiscord, member: &Member) -> bool {
    let Some(offered) = offered_to_member(&click.around, channel, member) else {
        return false;
    };
    let written = let_in(channel, &click.open, member.id(), offered).await;
    if let Err(error) = &written {
        let (channel_id, member_id) = (&channel.id, member.id());
        tracing::warn!(%error, channel_id, member_id, "membre non autorisé par la réservation");
    }
    written.is_ok()
}
