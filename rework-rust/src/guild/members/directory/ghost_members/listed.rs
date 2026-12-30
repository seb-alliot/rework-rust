//! The members one by one, with what keeps each from being kicked.
// Bot: ghostMembersService.ts, `listGhostMembers`, `buildProtectionContext`, `toRow`.
use runique::prelude::*;

use super::{
    Doing, STATUSES, enter, present,
    recount::{Status, activity_of, days_between, status_of},
    settings::Settings,
};
use base_database::db::now;
use base_discord::{
    rights::permissions::{BAN_MEMBERS, KICK_MEMBERS, MANAGE_GUILD, MODERATE_MEMBERS},
    server_content::server::{self, Member, Server},
};
use base_web::response::Failure;
use base_writing::{format::IsoDate, sent_values::cut_text};
use entities_servers::member_profile::{Column, Entity, Model};
use entities_team::{staff_member, staff_role};
use guild_core::{
    access::Own,
    network::{data_server, data_server_of},
};

const LONGEST_SEARCH: usize = 100;
const USUAL_PAGE_SIZE: f64 = 50.0;
const LARGEST_PAGE: f64 = 200.0;
const NO_NAME: &str = "Inconnu";
/// What shows a member runs the server, even outside the staff known to Kotbo.
const STAFF_PERMISSIONS: [u128; 4] = [MODERATE_MEMBERS, KICK_MEMBERS, BAN_MEMBERS, MANAGE_GUILD];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub user_id: String,
    pub username: String,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
    pub status: &'static str,
    /// From 0, seen lately, to 100, no sign at all.
    pub ghost_score: i64,
    pub joined_at: IsoDate,
    pub last_message_at: Option<IsoDate>,
    pub last_silent_activity_at: Option<IsoDate>,
    pub last_any_activity_at: Option<IsoDate>,
    pub message_count: i32,
    pub voice_time_seconds: i32,
    pub interaction_count: i32,
    /// Why they can't be kicked; empty when nothing stands in the way.
    pub protections: Vec<&'static str>,
    pub still_in_guild: bool,
}

/// What protects the members of a server.
pub(super) struct Safeguards {
    settings: Settings,
    staff_roles: HashSet<String>,
    staff: HashSet<String>,
    at: NaiveDateTime,
}

impl Safeguards {
    pub async fn of(db: &ADb, guild_id: &str, settings: Settings) -> Result<Self, DbErr> {
        let mut known = Self {
            settings,
            staff_roles: HashSet::new(),
            staff: HashSet::new(),
            at: now(),
        };
        if !known.settings.protect_staff {
            return Ok(known);
        }
        let data_id = data_server_of(db, guild_id, staff_member::Entity).await;
        let roles = search!(staff_role::Entity =>
            GuildId eq data_id.as_str(), Enabled eq true, DiscordRoleId not_null)
        .into_select()
        .select_only()
        .column(staff_role::Column::DiscordRoleId)
        .into_tuple::<Option<String>>()
        .all(db);
        let staff = search!(staff_member::Entity => GuildId eq data_id.as_str())
            .into_select()
            .select_only()
            .column(staff_member::Column::UserId)
            .into_tuple::<String>()
            .all(db);
        let (roles, staff) = tokio::try_join!(roles, staff)?;
        known.staff_roles = roles.into_iter().flatten().collect();
        known.staff = staff.into_iter().collect();
        Ok(known)
    }

    pub fn into_settings(self) -> Settings {
        self.settings
    }

    /// The status of the member now, which may not be the one last computed.
    pub fn status_of(&self, profile: &Model) -> Status {
        status_of(&activity_of(profile), &self.settings, self.at)
    }

    fn protections_of(&self, server: &Server, member: &Member) -> Vec<&'static str> {
        let wears = |role_id: &String| member.has_role(role_id);
        let runs_server = || {
            let mut permissions = STAFF_PERMISSIONS.into_iter();
            permissions.any(|permission| server.grants(member, permission))
        };
        let is_staff = || {
            self.staff_roles.iter().any(wears) || self.staff.contains(member.id()) || runs_server()
        };
        let reasons = [
            ("BOT", member.user.bot),
            (
                "BOOSTER",
                self.settings.protect_boosters && member.premium_since.is_some(),
            ),
            ("STAFF", self.settings.protect_staff && is_staff()),
            (
                "PROTECTED_ROLE",
                self.settings.protected_role_ids.iter().any(wears),
            ),
        ];
        let reasons = reasons.into_iter().filter(|(_, applies)| *applies);
        reasons.map(|(reason, _)| reason).collect()
    }

    /// `profile` as listed; `present` is the member when they are still there.
    pub fn row(&self, profile: Model, server: Option<&Server>, present: Option<&Member>) -> Row {
        let status = self.status_of(&profile);
        let mut protections = match (server, present) {
            (Some(server), Some(member)) => self.protections_of(server, member),
            _ => Vec::new(),
        };
        if status == Status::New {
            protections.push("GRACE_PERIOD");
        }
        let silent = [
            profile.voice_last_joined_at,
            profile.voice_last_left_at,
            profile.last_reaction_at,
            profile.last_dashboard_login_at,
        ];
        let last_silent = silent.into_iter().flatten().max();
        let last_any = Ord::max(last_silent, profile.last_message_at);
        Row {
            status: status.name(),
            ghost_score: last_any.map_or(100, |last| self.score(last)),
            joined_at: IsoDate(profile.guild_joined_at.unwrap_or(profile.first_seen_at)),
            last_message_at: profile.last_message_at.map(IsoDate),
            last_silent_activity_at: last_silent.map(IsoDate),
            last_any_activity_at: last_any.map(IsoDate),
            message_count: profile.message_count,
            voice_time_seconds: profile.voice_time_seconds,
            interaction_count: profile.interaction_count,
            protections,
            still_in_guild: present.is_some(),
            user_id: profile.user_id,
            username: profile.username.unwrap_or_else(|| NO_NAME.to_string()),
            display_name: profile.display_name,
            avatar_url: profile.avatar_url,
        }
    }

    fn score(&self, last_seen: NaiveDateTime) -> i64 {
        let idle = days_between(last_seen, self.at).max(0.0);
        let enough = f64::from(Ord::max(self.settings.inactive_days, 1));
        ((idle / enough).min(1.0) * 100.0).round() as i64
    }
}

/// The least recently seen first.
pub(super) fn quietest_first(members: Select<Entity>) -> Select<Entity> {
    members
        .order_by_asc(Column::LastMessageAt)
        .order_by_asc(Column::LastSeenAt)
}

/// The rows of `profiles`, with what Discord says of each.
pub(super) async fn rows(
    guild_id: &str,
    safeguards: &Safeguards,
    profiles: Vec<Model>,
) -> Result<Vec<Row>, Failure> {
    let (server, members) =
        tokio::try_join!(server::server(guild_id), server::all_members(guild_id))?;
    let known: HashMap<&str, &Member> =
        members.iter().map(|member| (member.id(), member)).collect();
    let server = (*server).as_ref();
    Ok(profiles
        .into_iter()
        .map(|profile| {
            let present = known.get(profile.user_id.as_str()).copied();
            safeguards.row(profile, server, present)
        })
        .collect())
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AskedMembers {
    status: String,
    search: String,
    only_prunable: String,
    page: String,
    page_size: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MembersAnswer {
    members: Vec<Row>,
    total: u64,
    page: u64,
    page_size: u64,
}

/// `GET /ghost-members/members?status=&search=&onlyPrunable=&page=&pageSize=`
pub async fn read_members(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Query(asked): Query<AskedMembers>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let sent = |text: &str, usual: f64| {
        let sent = text.trim().parse::<f64>().ok();
        sent.filter(|sent| sent.is_finite() && *sent != 0.0)
            .unwrap_or(usual)
    };
    let page = sent(&asked.page, 1.0).max(1.0) as u64;
    let page_size = sent(&asked.page_size, USUAL_PAGE_SIZE).clamp(1.0, LARGEST_PAGE) as u64;

    let mut listed = present(&data_id);
    let status = STATUSES
        .iter()
        .find(|status| status.name() == asked.status.as_str());
    if let Some(status) = status {
        listed = listed.filter(Column::GhostStatus.eq(status.name()));
    }
    let searched = cut_text(asked.search.trim(), LONGEST_SEARCH);
    if !searched.is_empty() {
        listed = listed.filter(search_cond!(db => Entity => or(
            "username" icontains searched,
            "displayName" icontains searched,
            "userId" icontains searched)));
    }
    let settings = Settings::of(db, &data_id).await?;
    let some = quietest_first(listed.clone())
        .offset(Ord::min(page - 1, u64::from(u32::MAX)) * page_size)
        .limit(page_size)
        .all(db);
    let (some, total, safeguards) = tokio::try_join!(
        some,
        listed.count(db),
        Safeguards::of(db, &member.guild_id, settings),
    )?;
    let mut members = rows(&member.guild_id, &safeguards, some).await?;
    if asked.only_prunable == "true" {
        members.retain(|row| row.protections.is_empty() && row.still_in_guild);
    }
    Ok(Json(MembersAnswer {
        members,
        total,
        page,
        page_size,
    })
    .into_response())
}
