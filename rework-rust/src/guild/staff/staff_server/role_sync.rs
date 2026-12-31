//! `POST /staff-server/{link_id}/sync`: copies the roles paired by a link from one server
//! to the other, for every member they share.
// Bot: staffServerService.ts, `fullSyncStaffRoles`.
use runique::prelude::*;

use super::{enter_to_configure, own_link};
use base_discord::{
    DiscordError,
    members::roles::{give, take},
    requests::recent::Recent,
    rights::permissions::ADMINISTRATOR,
    server_content::server::{Member, Server, ask_members, read_again},
};
use base_web::response::Failure;
use entities_team::{
    staff_server_link as link, staff_server_link::StaffServerSyncMode,
    staff_server_role_mapping as mapping,
};
use guild_core::{access::Own, language};

/// How many roles were given or taken, and how many members one couldn't be for.
#[derive(Clone, Copy, Default, Serialize)]
pub struct Copied {
    pub synced: usize,
    pub errors: usize,
}

/// A second click joins the copy under way instead of starting another.
static RUNS: LazyLock<Recent<Copied>> =
    LazyLock::new(|| Recent::new(Duration::ZERO, Duration::ZERO));

#[derive(Deserialize)]
pub struct LinkInPath {
    link_id: String,
}

pub async fn sync(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(LinkInPath { link_id }): Path<LinkInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_configure(db, &member).await?;
    own_link(db, &member.guild_id, &link_id).await?;
    // Gone through to the end even when the page is left meanwhile.
    let run = tokio::spawn(async move { copy_all(&engine.db, &link_id).await });
    let copied = run.await.map_err(|cause| {
        tracing::error!(%cause, "copie des rôles du staff interrompue");
        Failure::because(
            StatusCode::INTERNAL_SERVER_ERROR,
            "api.staff_link_setup_failed",
        )
    })??;
    Ok(Json(copied).into_response())
}

/// The roles a link pairs: the community's, then its staff's.
pub type Pairs = Vec<(Option<String>, Option<String>)>;

/// The links that count of a server, on either side, each with its roles.
pub async fn links_around(db: &ADb, guild_id: &str) -> Result<Vec<(link::Model, Pairs)>, DbErr> {
    let links = search!(link::Entity =>
        or(MainGuildId eq guild_id, StaffGuildId eq guild_id), Enabled eq true, asc CreatedAt)
    .all(db)
    .await?;
    let mut around = Vec::with_capacity(links.len());
    for link in links {
        let pairs = pairs_of(db, &link.id).await?;
        around.push((link, pairs));
    }
    Ok(around)
}

async fn pairs_of(db: &ADb, link_id: &str) -> Result<Pairs, DbErr> {
    search!(mapping::Entity => LinkId eq link_id, asc Id)
        .into_select()
        .select_only()
        .columns([
            mapping::Column::MainDiscordRoleId,
            mapping::Column::StaffDiscordRoleId,
        ])
        .into_tuple()
        .all(db)
        .await
}

/// Copies every role of the link; nothing for a link undone meanwhile.
pub async fn copy_all(db: &ADb, link_id: &str) -> Result<Copied, Failure> {
    let Some(link) = search!(link::Entity => Id eq link_id).first(db).await? else {
        return Ok(Copied::default());
    };
    let pairs = pairs_of(db, link_id).await?;
    let copy = RoleCopy::of(
        &link,
        &pairs,
        link.sync_mode == StaffServerSyncMode::StaffToMain,
    );
    let reason = language::spoken_on(db, &copy.target_id)
        .await
        .get("bot.x9_ss_reason_full_sync")
        .into_owned();
    Ok(*RUNS.get(link_id, true, copy.run(reason)).await?)
}

/// The roles that go from one server of a link to the other.
pub struct RoleCopy {
    /// The role on the server copied from, then the one on the other.
    pairs: Pairs,
    /// Given to whoever has one of the roles copied.
    simple_role: Option<String>,
    source_id: String,
    target_id: String,
}

impl RoleCopy {
    pub fn of(link: &link::Model, pairs: &Pairs, from_staff: bool) -> Self {
        let ends = (link.main_guild_id.clone(), link.staff_guild_id.clone());
        let (source_id, target_id) = if from_staff { (ends.1, ends.0) } else { ends };
        let pairs = pairs.iter().cloned();
        let is_two_way = link.sync_mode == StaffServerSyncMode::Bidirectional;
        Self {
            pairs: if from_staff {
                pairs.map(|(main, staff)| (staff, main)).collect()
            } else {
                pairs.collect()
            },
            simple_role: link.simple_staff_role_id.clone().filter(|_| !is_two_way),
            source_id,
            target_id,
        }
    }

    /// The server the roles are copied to.
    pub fn target_id(&self) -> &str {
        &self.target_id
    }

    pub fn is_simple_role(&self, role_id: &str) -> bool {
        self.simple_role.as_deref() == Some(role_id)
    }

    /// Whether one of these roles is among those copied.
    pub fn copies_one_of(&self, role_ids: &[String]) -> bool {
        self.pairs
            .iter()
            .any(|(from, _)| from.as_ref().is_some_and(|from| role_ids.contains(from)))
    }

    /// Whether the role `target_role` stands for one of these.
    pub fn stands_for_one_of(&self, target_role: &str, role_ids: &[String]) -> bool {
        self.pairs.iter().any(|(from, to)| {
            to.as_deref() == Some(target_role)
                && from.as_ref().is_some_and(|from| role_ids.contains(from))
        })
    }

    async fn run(self, reason: String) -> Result<Copied, DiscordError> {
        let mut copied = Copied::default();
        // Asked again: a role of the target may just have been made.
        let target = read_again(&self.target_id).await?;
        let Some(target) = (*target).as_ref() else {
            return Ok(copied);
        };
        let (sources, targets) =
            tokio::try_join!(ask_members(&self.source_id), ask_members(&self.target_id))?;
        let targets: HashMap<&str, &Member> =
            targets.iter().map(|member| (member.id(), member)).collect();

        for source in sources.iter().filter(|member| !member.user.bot) {
            let Some(member) = targets.get(source.id()) else {
                continue;
            };
            for (role_id, is_given) in self.changes(target, |id| source.has_role(id), member) {
                let (server_id, user_id) = (self.target_id.as_str(), member.id());
                let done = self.set(user_id, role_id, is_given, &reason).await;
                if let Err(error) = done {
                    tracing::warn!(%error, user_id, role_id, server_id, "rôle du staff non copié");
                    copied.errors += 1;
                    break;
                }
                copied.synced += 1;
            }
        }
        Ok(copied)
    }

    /// Gives the member of the target the role, or takes it from them.
    pub async fn set(
        &self,
        user_id: &str,
        role_id: &str,
        is_given: bool,
        reason: &str,
    ) -> Result<(), DiscordError> {
        if is_given {
            give(&self.target_id, user_id, role_id, reason).await
        } else {
            take(&self.target_id, user_id, role_id, reason).await
        }
    }

    /// The roles to give (`true`) to the member of the target, and to take from them.
    /// `has`: whether they have a role on the server copied from.
    pub fn changes<'a>(
        &'a self,
        target: &Server,
        has: impl Fn(&str) -> bool,
        member: &Member,
    ) -> Vec<(&'a str, bool)> {
        let mut changes = Vec::new();
        let mut follow = |role_id: &'a str, is_due: bool| {
            let Some(role) = target.roles.iter().find(|role| role.id == role_id) else {
                return;
            };
            // A role that opens everything is never given by a copy, only taken.
            let may_give = !target.is_everyone(role) && !role.grants(ADMINISTRATOR);
            let is_said = changes.iter().any(|(said, _)| *said == role_id);
            if member.has_role(role_id) != is_due && (!is_due || may_give) && !is_said {
                changes.push((role_id, is_due));
            }
        };
        let gives = |from: &Option<String>| from.as_deref().is_some_and(&has);
        // A role paired with several is due to whoever has one of them.
        for (from, to) in &self.pairs {
            if let (Some(_), Some(to)) = (from, to) {
                let alike = self
                    .pairs
                    .iter()
                    .filter(|(_, other)| other.as_ref() == Some(to));
                follow(to, alike.into_iter().any(|(from, _)| gives(from)));
            }
        }
        if let Some(role_id) = &self.simple_role {
            follow(role_id, self.pairs.iter().any(|(from, _)| gives(from)));
        }
        changes
    }
}
