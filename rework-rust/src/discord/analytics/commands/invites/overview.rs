//! `/invites overview`: how many invitations the server has, the ones that serve the most,
//! who makes them, and how many were made lately.
use std::{cmp::Reverse, collections::BTreeMap};

use runique::{chrono::TimeDelta, prelude::*};

use super::{
    chart::{DAYS, chart},
    told_of, with_code,
};
use base_database::db::now;
use base_discord::{
    DiscordError,
    requests::{
        api::as_bot,
        checked_id,
        messages::{Embed, Message},
    },
    server_content::{
        invitations::{self, Invitation},
        server,
    },
};
use base_writing::sent_values::date_in;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::PRIMARY,
    sending::calls::CommandCall,
};
use entities_measures::{guild_invite, member_invite};
use entities_protection::raid_protection_config as protection;

/// Discord makes no more of them for a server.
const MOST_INVITATIONS: usize = 1000;
const SHOWN: usize = 3;

/// The invitation of the server's own address.
#[derive(Deserialize)]
struct Vanity {
    #[serde(default)]
    code: Option<String>,
    #[serde(default)]
    uses: u32,
}

#[derive(Default)]
struct Creator {
    invited: i64,
    created: i64,
}

pub async fn overview(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    let message = if call.is_privileged {
        match described(call, guild_id).await {
            Ok(embed) => Message::embed(embed),
            Err(failure) => Message::text(told_of(call, &failure, "inv_err_overview")),
        }
    } else {
        Message::text(said(call.lang, "inv_err_manage_guild"))
    };
    call.edit_answer(&message).await
}

async fn described(call: &CommandCall, guild_id: &str) -> Result<Embed, Failed> {
    let (db, lang) = (&call.engine.db, call.lang);
    let invitations = async {
        let read = invitations::of_server(guild_id).await;
        read.map_err(|error| Failed::from(with_code(error)))
    };
    let (invitations, invited, made, most, vanity) = tokio::try_join!(
        invitations,
        invited(db, guild_id),
        made_lately(db, guild_id),
        automatic_limit(db, guild_id),
        async { Ok::<_, Failed>(vanity(guild_id).await) },
    )?;

    let count = invitations.len();
    let inactive = invitations.iter().filter(|it| is_over(it)).count();
    let percent = match count {
        0 => 0,
        // Rounded to the nearest, up from a half.
        count => (200 * inactive + count) / (2 * count),
    };
    let limit = match most {
        Some(most) => said_with(
            lang,
            "inv_overview_autolimit",
            &[("limit", &most.to_string())],
        ),
        None => said(lang, "inv_overview_autolimit_off"),
    };
    let counted = [
        said_with(
            lang,
            "inv_overview_count",
            &[
                ("count", &count.to_string()),
                ("limit", &MOST_INVITATIONS.to_string()),
            ],
        ),
        said_with(
            lang,
            "inv_overview_inactive",
            &[
                ("percent", &percent.to_string()),
                ("count", &inactive.to_string()),
            ],
        ),
        limit,
    ];

    let or_empty = |lines: Vec<String>| {
        if lines.is_empty() {
            said(lang, "inv_overview_empty")
        } else {
            lines.join("\n")
        }
    };
    let used = most_used(call, &invitations, vanity.as_ref());
    let creators = first_creators(call, &invitations, invited);
    Ok(Embed {
        title: said(lang, "inv_overview_title"),
        description: Some(counted.join("\n")),
        color: PRIMARY,
        fields: vec![
            (
                said(lang, "inv_overview_top_invites"),
                or_empty(used),
                false,
            ),
            (
                said(lang, "inv_overview_top_creators"),
                or_empty(creators),
                false,
            ),
            (
                said_with(lang, "inv_overview_chart", &[("days", &DAYS.to_string())]),
                chart(call, &made),
                false,
            ),
        ],
        ..Embed::default()
    })
}

/// Whether nobody can use it any more.
fn is_over(invitation: &Invitation) -> bool {
    let ends_at = invitation.expires_at.as_deref().and_then(date_in);
    let most = invitation.max_uses.filter(|most| *most != 0);
    ends_at.is_some_and(|at| at <= now())
        || most.is_some_and(|most| invitation.uses.unwrap_or(0) >= most)
}

/// How many members each inviter brought.
async fn invited(db: &ADb, guild_id: &str) -> Result<Vec<(String, i64)>, Failed> {
    use member_invite::Column;

    let invited = search!(member_invite::Entity => GuildId eq guild_id, InviterId not_null)
        .into_select()
        .select_only()
        .column(Column::InviterId)
        .column_as(Column::Id.count(), "invited")
        .group_by(Column::InviterId)
        .into_tuple()
        .all(db)
        .await?;
    Ok(invited)
}

/// When each of the latest invitations was made, and whether it is gone.
async fn made_lately(db: &ADb, guild_id: &str) -> Result<Vec<(NaiveDateTime, bool)>, Failed> {
    use guild_invite::Column;

    let since = now() - TimeDelta::days(DAYS);
    let made = search!(guild_invite::Entity => GuildId eq guild_id, CreatedAt gte since)
        .into_select()
        .select_only()
        .columns([Column::CreatedAt, Column::IsDeleted])
        .into_tuple()
        .all(db)
        .await?;
    Ok(made)
}

/// How many invitations the bot leaves on the server; `None` when it removes none.
async fn automatic_limit(db: &ADb, guild_id: &str) -> Result<Option<i32>, Failed> {
    let set = search!(protection::Entity => GuildId eq guild_id)
        .into_select()
        .select_only()
        .column(protection::Column::InviteAutoLimit)
        .into_tuple::<Option<i32>>()
        .one(db)
        .await?;
    Ok(set.flatten().filter(|most| *most != 0))
}

/// `None` for a server without one, or when it can't be read.
async fn vanity(guild_id: &str) -> Option<Vanity> {
    let known = server::server(guild_id).await.ok()?;
    let has_one = (*known).as_ref()?.vanity_url_code.is_some();
    if !has_one {
        return None;
    }
    let read: Result<Vanity, DiscordError> = async {
        let guild_id = checked_id(guild_id)?;
        as_bot(&format!("/guilds/{guild_id}/vanity-url")).await
    }
    .await;
    read.inspect_err(|error| tracing::warn!(%error, guild_id, "URL personnalisée illisible"))
        .ok()
}

fn most_used(
    call: &CommandCall,
    invitations: &[Invitation],
    vanity: Option<&Vanity>,
) -> Vec<String> {
    let vanity = vanity.filter(|vanity| vanity.uses > 0);
    let vanity = vanity.and_then(|vanity| Some((vanity.code.as_deref()?, vanity.uses, true)));
    let mut used: Vec<(&str, u32, bool)> = invitations
        .iter()
        .map(|it| (it.code.as_str(), it.uses.unwrap_or(0), false))
        .chain(vanity.filter(|(code, _, _)| !code.is_empty()))
        .collect();
    used.sort_by_key(|(_, uses, _)| Reverse(*uses));
    let lines = used.into_iter().take(SHOWN).map(|(code, uses, is_vanity)| {
        let uses = uses.to_string();
        let values = [("code", code), ("uses", uses.as_str())];
        let line = said_with(call.lang, "inv_overview_invite_line", &values);
        if is_vanity {
            format!("{} · {line}", said(call.lang, "inv_overview_vanity"))
        } else {
            line
        }
    });
    lines.collect()
}

/// The first by members brought, or by invitations still there when it is asked for.
fn first_creators(
    call: &CommandCall,
    invitations: &[Invitation],
    invited: Vec<(String, i64)>,
) -> Vec<String> {
    let mut creators: BTreeMap<String, Creator> = BTreeMap::new();
    for inviter in invitations.iter().filter_map(|it| it.inviter.as_ref()) {
        creators.entry(inviter.id.clone()).or_default().created += 1;
    }
    for (user_id, invited) in invited {
        creators.entry(user_id).or_default().invited = invited;
    }
    let by_created = call.text("sort") == Some("created");
    let rank = |creator: &Creator| {
        if by_created {
            creator.created
        } else {
            creator.invited
        }
    };
    let mut first: Vec<(String, Creator)> = creators
        .into_iter()
        .filter(|(_, creator)| rank(creator) > 0)
        .collect();
    first.sort_by_key(|(_, creator)| Reverse(rank(creator)));
    let lines = first.iter().take(SHOWN).map(|(user_id, creator)| {
        let (invited, created) = (creator.invited.to_string(), creator.created.to_string());
        let values = [
            ("user", user_id.as_str()),
            ("invited", invited.as_str()),
            ("created", created.as_str()),
        ];
        said_with(call.lang, "inv_overview_creator_line", &values)
    });
    lines.collect()
}
