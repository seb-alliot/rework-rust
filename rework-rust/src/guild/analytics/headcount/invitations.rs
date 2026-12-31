//! `GET /analytics/invites?days=`: the invitations of the server, who made them,
//! and who came by each one day after day. The codes that brought someone are
//! there even once removed.
use runique::{
    chrono::{DateTime, Utc},
    prelude::*,
    translation::t,
};

use crate::{
    Asked, enter_to_read,
    reading::periods::{each_day, key, leading_whole_number, moved, start_of_day, text_asked},
};
use base_database::db::now;
use base_discord::server_content::{
    invitations::{self, Invitation},
    server,
};
use base_discord_people::{
    identities::{account_avatar, of_members},
    present_members::usual_picture,
};
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_measures::member_invite::{Column, Entity};
use guild_core::access::InGuild;

const USUAL_DAYS: i64 = 30;
const PICTURE: u16 = 64;
/// What the bot writes for who isn't known.
const UNKNOWN: &str = "Inconnu";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownInvitation<'a> {
    pub code: &'a str,
    pub inviter_id: Option<&'a str>,
    pub inviter_tag: String,
    pub inviter_avatar_url: Option<String>,
    pub created_by: String,
    pub uses: u32,
    pub max_uses: Option<u32>,
    pub expires_at: Option<IsoDate>,
    pub created_at: Option<IsoDate>,
    pub trend: Trend<'a>,
}

/// Who came by it, day after day.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Trend<'a> {
    pub labels: &'a [String],
    pub counts: Vec<i64>,
    pub total_joined: i64,
}

/// `GET /analytics/invites?days=`, or `?period=`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(mut asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_read(db, &member, &mut asked).await?;
    let guild_id = member.guild_id.as_str();
    let days = text_asked(&asked, "days")
        .or_else(|| text_asked(&asked, "period"))
        .and_then(leading_whole_number)
        .filter(|days| *days != 0)
        .unwrap_or(USUAL_DAYS)
        .clamp(1, 365);
    let today = now().date();
    let start = moved(today, 1 - days);
    let labels: Vec<String> = each_day(start, today).into_iter().map(key).collect();

    if server::server(guild_id).await?.is_none() {
        let why = t("api.discord_server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    // Without the right to read them, only those that brought someone are shown.
    let invitations = match invitations::of_server(guild_id).await {
        Ok(invitations) => invitations,
        Err(error) => {
            tracing::warn!(%error, guild_id, "invitations du serveur illisibles");
            Vec::new()
        }
    };
    let joined = search!(Entity =>
        GuildId eq guild_id, JoinedAt gte start_of_day(start), InviteCode not_null)
    .into_select()
    .select_only()
    .columns([Column::InviteCode, Column::JoinedAt])
    .into_tuple::<(String, NaiveDateTime)>()
    .all(db)
    .await?;
    let mut arrivals: HashMap<String, HashMap<String, i64>> = HashMap::new();
    for (code, at) in joined {
        let days = arrivals.entry(code).or_default();
        *days.entry(key(at.date())).or_default() += 1;
    }
    let trend = |code: &str| {
        let days = arrivals.get(code);
        let count = |day: &String| days.and_then(|days| days.get(day)).copied().unwrap_or(0);
        let counts: Vec<i64> = labels.iter().map(count).collect();
        Trend {
            labels: &labels,
            total_joined: counts.iter().sum(),
            counts,
        }
    };

    let inviters: HashSet<&str> = invitations
        .iter()
        .filter_map(|invitation| Some(invitation.inviter.as_ref()?.id.as_str()))
        .collect();
    let inviters: Vec<&str> = inviters.into_iter().collect();
    let known = of_members(db, guild_id, &inviters, PICTURE).await?;
    let listed = |invitation: &'_ Invitation| {
        let inviter = invitation.inviter.as_ref();
        let tag = inviter.map_or_else(|| UNKNOWN.to_string(), |inviter| inviter.tag());
        let name = inviter.and_then(|inviter| known.get(&inviter.id));
        (tag, name.map(|known| known.name.clone()))
    };
    let mut shown: Vec<ShownInvitation<'_>> = invitations
        .iter()
        .map(|invitation| {
            let (tag, name) = listed(invitation);
            let inviter = invitation.inviter.as_ref();
            ShownInvitation {
                code: &invitation.code,
                inviter_id: inviter.map(|inviter| inviter.id.as_str()),
                created_by: name.unwrap_or_else(|| tag.clone()),
                inviter_tag: tag,
                inviter_avatar_url: inviter.map(|inviter| {
                    account_avatar(inviter, PICTURE).unwrap_or_else(|| usual_picture(&inviter.id))
                }),
                uses: invitation.uses.unwrap_or(0),
                max_uses: invitation.max_uses,
                expires_at: date_in(invitation.expires_at.as_deref()),
                created_at: date_in(invitation.created_at.as_deref()),
                trend: trend(&invitation.code),
            }
        })
        .collect();
    let still_there: HashSet<&str> = shown.iter().map(|one| one.code).collect();
    let mut removed: Vec<&str> = arrivals
        .keys()
        .map(String::as_str)
        .filter(|code| !still_there.contains(code))
        .collect();
    removed.sort_unstable();
    shown.extend(removed.into_iter().map(|code| ShownInvitation {
        code,
        inviter_id: None,
        inviter_tag: UNKNOWN.to_string(),
        inviter_avatar_url: None,
        created_by: UNKNOWN.to_string(),
        uses: 0,
        max_uses: None,
        expires_at: None,
        created_at: None,
        trend: trend(code),
    }));
    shown.sort_by_key(|invitation| std::cmp::Reverse(invitation.uses));
    Ok(Json(shown).into_response())
}

fn date_in(sent: Option<&str>) -> Option<IsoDate> {
    let date: DateTime<Utc> = sent?.parse().ok()?;
    Some(IsoDate(date.naive_utc()))
}
