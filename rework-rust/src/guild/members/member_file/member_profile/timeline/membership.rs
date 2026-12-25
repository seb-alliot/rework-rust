//! When the member joined and left, and whom they brought in.
use runique::{
    prelude::*,
    translation::{t, tf},
    utils::aliases::ADb,
};

use super::{Actor, Event, MEMBERSHIP, Page};
use crate::member_file::member_profile::rounded;
use entities_measures::member_invite as arrival;
use entities_servers::member_profile as profile;

const SECONDS_IN_DAY: f64 = 86_400.0;

pub async fn arrivals(db: &ADb, page: Page<'_>) -> Result<Vec<Event>, DbErr> {
    let arrivals = arrival::Entity::find()
        .filter(arrival::Column::GuildId.eq(page.servers.own))
        .filter(arrival::Column::UserId.eq(page.user_id))
        .filter(arrival::Column::JoinedAt.lt(page.before))
        .order_by_desc(arrival::Column::JoinedAt)
        .limit(page.size)
        .all(db)
        .await?;

    let mut events = Vec::new();
    for arrival in arrivals {
        // Discord doesn't always tell which invitation was used.
        let code = arrival
            .invite_code
            .as_deref()
            .filter(|code| !code.is_empty());
        let inviter = arrival.inviter_tag.as_deref().filter(|tag| !tag.is_empty());
        let invitation = code.map(|code| match inviter {
            Some(inviter) => tf("api.member_event_invite_from", &[code, inviter]),
            None => tf("api.member_event_invite", &[code]),
        });
        let mut joined = Event::new(
            MEMBERSHIP,
            "member.joined",
            format!("join:{}", arrival.id),
            arrival.joined_at,
            t("api.member_event_joined").into_owned(),
        )
        .described(invitation)
        .by(Actor::if_any(
            arrival.inviter_id.clone(),
            arrival.inviter_tag.clone(),
        ))
        .toned("success");
        if let Some(code) = code {
            joined = joined.linked(format!("/invitations/{code}"));
        }
        events.push(joined);

        if let Some(left) = arrival.left_at.filter(|left| *left < page.before) {
            let stayed = (left - arrival.joined_at).num_milliseconds() as f64 / 1_000.0;
            let days = rounded(stayed / SECONDS_IN_DAY);
            let after = if days < 1.0 {
                t("api.member_event_left_same_day").into_owned()
            } else {
                tf("api.member_event_left_after", &[days])
            };
            events.push(
                Event::new(
                    MEMBERSHIP,
                    "member.left",
                    format!("leave:{}", arrival.id),
                    left,
                    t("api.member_event_left").into_owned(),
                )
                .described(Some(after)),
            );
        }
    }
    Ok(events)
}

pub async fn invited(db: &ADb, page: Page<'_>) -> Result<Vec<Event>, DbErr> {
    let invited = arrival::Entity::find()
        .filter(arrival::Column::GuildId.eq(page.servers.own))
        .filter(arrival::Column::InviterId.eq(page.user_id))
        .filter(arrival::Column::JoinedAt.lt(page.before))
        .order_by_desc(arrival::Column::JoinedAt)
        .limit(page.size)
        .all(db)
        .await?;
    if invited.is_empty() {
        return Ok(Vec::new());
    }

    let names: Vec<(String, Option<String>, Option<String>)> = profile::Entity::find()
        .select_only()
        .columns([
            profile::Column::UserId,
            profile::Column::DisplayName,
            profile::Column::Username,
        ])
        .filter(profile::Column::GuildId.eq(page.servers.data))
        .filter(profile::Column::UserId.is_in(invited.iter().map(|one| one.user_id.as_str())))
        .into_tuple()
        .all(db)
        .await?;
    let names: HashMap<String, String> = names
        .into_iter()
        .filter_map(|(id, shown, username)| Some((id, shown.or(username)?)))
        .collect();

    let events = invited.into_iter().map(|one| {
        let name = names.get(&one.user_id);
        let title = match name {
            Some(name) => tf("api.member_event_invited", &[name]),
            None => t("api.member_event_invited_unknown").into_owned(),
        };
        let state = if one.left_at.is_some() {
            "api.member_event_invited_gone"
        } else {
            "api.member_event_invited_here"
        };
        Event::new(
            MEMBERSHIP,
            "member.invited",
            format!("invited:{}", one.id),
            one.joined_at,
            title,
        )
        .described(Some(t(state).into_owned()))
        .by(Actor::known(one.user_id.clone(), name.cloned()))
        .linked(format!("/members/{}", one.user_id))
        .toned("info")
    });
    Ok(events.collect())
}
