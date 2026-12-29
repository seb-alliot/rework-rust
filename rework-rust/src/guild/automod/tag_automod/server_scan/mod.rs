//! Who the rules on the tags touch among the members already there, and applying the
//! settings to them.
// Bot: tagAutomodService.ts, `scanTagMembers`, `applyTagRescan`.
mod alert;
mod applied;
mod decision;
mod sanction;
mod tag_likeness;

use std::time::Duration;

use runique::{
    prelude::*,
    translation::{Lang, t},
};

use super::note;
use base_discord::server_content::server::{self, Member, Server};
use base_discord_people::identities::any_avatar_of;
use base_scheduling::background::run_in_background;
use base_web::response::Failure;
use guild_core::{access::InGuild, language};

use applied::Deciding;
pub use decision::known_action;
use decision::{Hit, Settings};
pub use tag_likeness::Aim;

/// Nobody is looked at past them.
const MOST_SCANNED: usize = 50_000;
/// The matches listed; all are counted.
const MOST_LISTED: usize = 200;
const AVATAR_SIZE: u16 = 64;
/// Between two members the settings are applied to.
const MEMBER_PAUSE: Duration = Duration::from_millis(400);

/// A rule tried before it is saved.
pub struct Draft {
    pub name: String,
    pub aim: Aim,
    pub action: &'static str,
}

#[derive(Default)]
pub struct Found {
    pub scanned: usize,
    pub with_tag: usize,
    pub total: usize,
    pub matches: Vec<Match>,
}

pub struct Match {
    pub user_id: String,
    pub username: String,
    pub display_name: String,
    pub avatar_url: String,
    pub tag: String,
    pub action: &'static str,
    pub trigger: &'static str,
    pub rule_name: Option<String>,
}

/// Whom the settings touch today, or the rule `draft` alone. Whoever calls it has checked
/// the rights of the member.
pub async fn scan(
    engine: &AEngine,
    guild_id: &str,
    draft: Option<&Draft>,
) -> Result<Found, Failure> {
    let settings = Settings::of(engine, guild_id).await?;
    let scanned = Scanned::of(guild_id).await?;
    let wearers = scanned.wearers();
    let mut found = Found {
        scanned: scanned.people().count(),
        with_tag: wearers.len(),
        ..Found::default()
    };
    let touched: Vec<(&Member, &str, Hit)> = match (draft, &settings) {
        (Some(draft), _) => wearers
            .into_iter()
            .filter(|(member, ..)| {
                let settings = settings.as_ref();
                !settings.is_some_and(|settings| settings.spares(&scanned.server, member))
            })
            .filter(|(_, server_id, tag)| draft.aim.touches(server_id, tag))
            .map(|(member, _, tag)| (member, tag, Hit::tried(draft.action)))
            .collect(),
        (None, Some(settings)) => scanned.touched(engine, settings).await?,
        (None, None) => Vec::new(),
    };
    found.total = touched.len();
    found.matches = touched
        .into_iter()
        .take(MOST_LISTED)
        .map(|(member, tag, hit)| Match {
            user_id: member.id().to_string(),
            username: member.user.username.clone(),
            display_name: member.shown_name().to_string(),
            avatar_url: any_avatar_of(guild_id, member, AVATAR_SIZE),
            tag: tag.to_string(),
            action: hit.action,
            trigger: hit.trigger,
            rule_name: match draft {
                Some(draft) => Some(draft.name.clone()),
                None => hit.rule.map(|rule| rule.name),
            },
        })
        .collect();
    Ok(found)
}

/// Applies the settings to every member they touch, one after the other in the
/// background; gives how many there are.
pub async fn apply_to_all(engine: &AEngine, member: &InGuild) -> Result<usize, Failure> {
    let guild_id = member.guild_id.as_str();
    let mut touched = Vec::new();
    if let Some(settings) = Settings::of(engine, guild_id).await? {
        let scanned = Scanned::of(guild_id).await?;
        let found = scanned.touched(engine, &settings).await?;
        touched = found
            .into_iter()
            .map(|(member, ..)| member.id().to_string())
            .collect();
        let lang = language::spoken_on(&engine.db, guild_id).await;
        let work = apply_one_by_one(
            engine.clone(),
            settings,
            scanned.server,
            touched.clone(),
            lang,
        );
        run_in_background("analyse des tags d'un serveur", work);
    }
    let details = format!("{} membre(s) concerné(s)", touched.len());
    note(&engine.db, member, "Analyse des tags du serveur", &details).await;
    Ok(touched.len())
}

/// Each one is read again: they may have taken the tag off meanwhile.
async fn apply_one_by_one(
    engine: AEngine,
    settings: Settings,
    server: Server,
    user_ids: Vec<String>,
    lang: Lang,
) -> Result<(), DbErr> {
    let deciding = Deciding {
        engine: &engine,
        settings: &settings,
        server: &server,
        lang,
    };
    for user_id in user_ids {
        let member = match server::ask_member(server.id(), &user_id).await {
            Ok(member) => member,
            Err(error) => {
                tracing::warn!(%error, user_id, "membre au tag analysé non relu");
                None
            }
        };
        let Some(member) = member else { continue };
        let Some((server_id, tag, _)) = member.user.server_tag() else {
            continue;
        };
        let flagged = settings.flagged(&engine, &[server_id]).await?;
        let hit = settings.decide(&user_id, (server_id, tag), flagged.contains(server_id));
        if let Some(hit) = hit {
            deciding.apply(&member, (server_id, tag), &hit).await;
        }
        tokio::time::sleep(MEMBER_PAUSE).await;
    }
    Ok(())
}

/// The server and its members, as Discord gives them.
struct Scanned {
    server: Server,
    members: Arc<Vec<Member>>,
}

impl Scanned {
    async fn of(guild_id: &str) -> Result<Self, Failure> {
        let (server, members) =
            tokio::try_join!(server::ask_server(guild_id), server::all_members(guild_id))?;
        let Some(server) = server else {
            let why = t("api.tag_bot_absent");
            return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
        };
        Ok(Self { server, members })
    }

    fn people(&self) -> impl Iterator<Item = &Member> {
        let people = self.members.iter().filter(|member| !member.user.bot);
        people.take(MOST_SCANNED)
    }

    /// Who wears the tag of another server, with that server and the tag.
    fn wearers(&self) -> Vec<(&Member, &str, &str)> {
        self.people()
            .filter_map(|member| {
                let (server_id, tag, _) = member.user.server_tag()?;
                (server_id != self.server.id()).then_some((member, server_id, tag))
            })
            .collect()
    }

    /// Those the settings do something to, with their tag.
    async fn touched(
        &self,
        engine: &AEngine,
        settings: &Settings,
    ) -> Result<Vec<(&Member, &str, Hit)>, DbErr> {
        let mut wearers = self.wearers();
        wearers.retain(|(member, ..)| !settings.spares(&self.server, member));
        let servers: HashSet<&str> = wearers.iter().map(|(_, server_id, _)| *server_id).collect();
        let servers: Vec<&str> = servers.into_iter().collect();
        let flagged = settings.flagged(engine, &servers).await?;
        let touched = wearers.into_iter().filter_map(|(member, server_id, tag)| {
            let is_flagged = flagged.contains(server_id);
            let hit = settings.decide(member.id(), (server_id, tag), is_flagged)?;
            Some((member, tag, hit))
        });
        Ok(touched.collect())
    }
}
