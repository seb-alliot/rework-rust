//! `GET /members/{user_id}`: the whole file of a member, which their sheet and their
//! detailed file read.
// Bot: shared/memberCase.ts, `buildMemberCaseData`.
mod accounts;
pub mod boosts;
pub mod elsewhere;
mod invitations;
mod logs;
mod messages;
mod past;
mod profile;
mod talks;

use runique::{
    aliases::ADb,
    prelude::{serde_json::Value, *},
    translation::{t, tf},
};

use self::profile::{Known, Profile, ServerTag, ShownRole};
use super::{banner::in_time, member_profile::MEMBERS};
use crate::member_file::member_profile::linked_accounts;
use base_discord::server_content::server;
use base_redis::{
    discord_people::{shown_account, shown_member},
    member_directory,
};
use base_web::response::Failure;
use entities_sanctions::{sanction, sanction_report as report};
use entities_servers::member_profile as kept_profile;
use entities_team::staff_member;
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::{data_server, data_server_of},
};
use guild_moderation::{
    given_sanctions::sanctions::ShownLatest, written_reports::reports::ListedLatest,
};

/// The sanctions and the reports read.
const MOST_READ: u64 = 200;
const GRAPH_PICTURE: u16 = 128;

/// The member a part of the file is read for.
#[derive(Clone, Copy)]
struct About<'a> {
    engine: &'a AEngine,
    db: &'a ADb,
    guild_id: &'a str,
    /// The server its members are kept under.
    data_id: &'a str,
    user_id: &'a str,
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    /// `later` for a page that asks for the banner apart: Discord is then only asked for
    /// the account of somebody who left.
    pub banner: String,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path((_, sent)): Path<(String, String)>,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    if !member.access.can_manage_settings()
        && Sections::of_any_module(db, &member).await?.hides(MEMBERS)
    {
        return Err(sections::closed(MEMBERS));
    }
    let data_id = data_server(db, guild_id).await;
    let Some(user_id) = accounts::account_of(db, guild_id, &sent).await? else {
        return Err(unknown());
    };
    let about = About {
        engine: &engine,
        db,
        guild_id,
        data_id: &data_id,
        user_id: &user_id,
    };
    Box::pin(file(about, &member, asked.banner == "later")).await
}

fn unknown() -> Failure {
    let why = t("api.member_not_found_or_invalid");
    Failure::refused(StatusCode::NOT_FOUND, &why)
}

async fn file(
    about: About<'_>,
    reader: &InGuild,
    is_banner_later: bool,
) -> Result<Response, Failure> {
    let About {
        engine,
        db,
        guild_id,
        data_id,
        user_id,
    } = about;
    let found = server::server(guild_id).await?;
    let Some(found) = (*found).as_ref() else {
        return Err(unknown());
    };
    let accounts = linked_accounts::of_member_or_alone(db, data_id, user_id).await;
    let from_discord = async {
        if is_banner_later {
            let present = in_time(shown_member(engine, guild_id, user_id)).await;
            let account = match present {
                Some(_) => None,
                None => in_time(shown_account(engine, user_id)).await,
            };
            return Ok((present, account));
        }
        let present = in_time(shown_member(engine, guild_id, user_id));
        let account = in_time(shown_account(engine, user_id));
        Ok::<_, DbErr>(tokio::join!(present, account))
    };
    let sanction_data_id = data_server_of(db, guild_id, sanction::Entity).await;
    let sanctions = search!(sanction::Entity =>
        GuildId eq sanction_data_id.as_str(), TargetUserId in (accounts), desc CreatedAt)
    .limit(MOST_READ)
    .all(db);
    let reports = search!(report::Entity =>
        GuildId eq sanction_data_id.as_str(), MemberReference in (accounts), desc CreatedAt)
    .limit(MOST_READ)
    .all(db);
    let kept = search!(kept_profile::Entity => GuildId eq data_id, UserId eq user_id).first(db);
    let staff_data_id = data_server_of(db, guild_id, staff_member::Entity).await;
    let staff =
        search!(staff_member::Entity => GuildId eq staff_data_id, UserId eq user_id).first(db);
    let ((present, account), kept, staff, sanctions, reports, journal, latest) = tokio::try_join!(
        from_discord,
        kept,
        staff,
        sanctions,
        reports,
        logs::read(db, guild_id, user_id),
        invitations::latest(db, guild_id, user_id),
    )?;
    let account = account
        .as_ref()
        .or(present.as_ref().map(|there| &there.user));
    let is_known = account.is_some() || kept.is_some();
    if !is_known && sanctions.is_empty() && journal.is_empty() && reports.is_empty() {
        return Err(unknown());
    }

    let refuses_presence = kept
        .as_ref()
        .is_some_and(|kept| kept.presence_tracking_opt_out);
    let presence = if present.is_none() || refuses_presence {
        None
    } else {
        let presences = member_directory::presences(engine, guild_id, &[user_id]).await;
        presences.get(user_id).copied()
    };
    let known = Known {
        user_id,
        server: found,
        present: present.as_ref(),
        account,
        kept: kept.as_ref(),
        staff: staff.as_ref(),
        presence,
    };
    let kept_arrival = kept.as_ref().and_then(|kept| kept.guild_joined_at);
    let written = logs::invitation_in(&journal);
    // Same archive as the messages of the sheet, for the same readers.
    let sent = async {
        if reader.access.can_moderate() {
            messages::read(db, guild_id, user_id).await
        } else {
            Ok(Vec::new())
        }
    };
    let (invite, created, sent, boosts, history, candidatures) = tokio::try_join!(
        invitations::came_by(about, latest, written, known.joined_at().or(kept_arrival)),
        invitations::created(db, guild_id, user_id),
        sent,
        boosts::read(db, guild_id, user_id),
        past::names_and_pictures(db, data_id, user_id),
        past::candidatures(db, guild_id, user_id),
    )?;
    let (cross_server_sanctions, cross_server_links, linked, verifications) = tokio::try_join!(
        elsewhere::sanctions(db, guild_id, &accounts),
        elsewhere::links(about),
        accounts::linked(about, &accounts),
        accounts::verifications(db, guild_id, user_id),
    )?;
    let centre = talks::Centre {
        user_id,
        name: known
            .name()
            .map_or_else(|| tf("api.unnamed_user", &[user_id]), str::to_string),
        avatar: known.account_picture(GRAPH_PICTURE),
    };
    let worn = known.worn_tag();
    let server_of_tag = async {
        match &worn {
            Some(worn) => past::server_named(db, worn.guild_id).await,
            None => Ok((None, None)),
        }
    };
    let recent_message_count = sent.len();
    let ((connections, connections_note), interaction_graph, messages_by_channel, server_of_tag) = tokio::join!(
        accounts::connections(reader, user_id),
        talks::graph(engine, guild_id, centre, &journal),
        messages::by_channel(engine, found, sent),
        server_of_tag,
    );
    let server_of_tag = server_of_tag?;
    let roles = known.roles();
    let logs = logs::shown(&journal);
    let answer = File {
        profile: known.profile(&roles),
        invite,
        created_invites: created,
        roles: roles.iter().map(|role| ShownRole::from(*role)).collect(),
        effective_permissions: known
            .present
            .map(|present| found.permission_names_of(present))
            .unwrap_or_default(),
        sanctions: sanctions.into_iter().map(ShownLatest::from).collect(),
        recent_log_count: logs.len(),
        logs,
        messages_by_channel,
        recent_message_count,
        connections,
        connections_note,
        is_suspected: kept.as_ref().is_some_and(|kept| kept.is_suspected_dc),
        cross_server_sanctions,
        cross_server_links,
        interaction_graph,
        candidatures,
        sanction_reports: reports.into_iter().map(ListedLatest::from).collect(),
        linked_accounts: linked,
        verifications,
        boost: boosts::shown(boosts, known.boosting_since()),
        server_tag: worn.map(|worn| known.server_tag(worn, server_of_tag)),
        history,
    };
    Ok(Json(answer).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct File<'a> {
    profile: Profile<'a>,
    invite: Option<invitations::CameBy>,
    created_invites: Vec<invitations::Created>,
    roles: Vec<ShownRole<'a>>,
    effective_permissions: Vec<&'static str>,
    sanctions: Vec<ShownLatest>,
    logs: Vec<logs::ShownLog<'a>>,
    messages_by_channel: Vec<messages::OfChannel>,
    recent_message_count: usize,
    recent_log_count: usize,
    connections: Vec<Value>,
    connections_note: String,
    #[serde(rename = "isSuspectedDC")]
    is_suspected: bool,
    cross_server_sanctions: elsewhere::Sanctions,
    cross_server_links: elsewhere::Links,
    interaction_graph: talks::Graph,
    candidatures: Vec<past::Candidature>,
    sanction_reports: Vec<ListedLatest>,
    linked_accounts: Vec<accounts::Linked>,
    verifications: accounts::Verifications,
    boost: boosts::Boosts,
    server_tag: Option<ServerTag<'a>>,
    history: Vec<past::Change>,
}
