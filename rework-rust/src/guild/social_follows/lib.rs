//! `/api/dashboard/guilds/{guild_id}/social-follows`: the YouTube and Twitch
//! channels, GitHub repositories and Hugging Face accounts whose news the bot
//! posts on the server.
//!
//! Following stays with the bot: it asks each service whether the target
//! exists, with the keys only it has.
pub mod formulaires;
pub mod hugging_face_changes;
mod routes;
mod shown_follows;
pub mod unfollowing;

pub use routes::routes;
pub use shown_follows::{ShownGithub, ShownHuggingFace, ShownTwitch, ShownYoutube};

use runique::{prelude::*, utils::aliases::ADb};

use base_cache::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use entities_channels::{
    github_repo_follow as github, hugging_face_follow as hugging_face,
    twitch_channel_follow as twitch, youtube_channel_follow as youtube,
};
use guild_core::{
    access::InGuild,
    features::{
        rights::Rights,
        sections::{self, Sections},
    },
    journal,
};
use shown_follows::{shown_github, shown_hugging_face, shown_twitch, shown_youtube};

/// The module, and its section.
const SOCIAL_NETWORKS: &str = "social_networks";

/// Where what is followed is published.
#[derive(Clone, Copy)]
enum Service {
    YouTube,
    Twitch,
    GitHub,
    HuggingFace,
}

impl Service {
    /// As the journal names it.
    fn name(self) -> &'static str {
        match self {
            Self::YouTube => "YouTube",
            Self::Twitch => "Twitch",
            Self::GitHub => "GitHub",
            Self::HuggingFace => "Hugging Face",
        }
    }
}

/// Refuses a server where the module is off, and who may neither manage the
/// server nor do what `may` asks of the section.
async fn enter(db: &ADb, member: &InGuild, may: fn(Rights) -> bool) -> Result<(), Failure> {
    let sections = Sections::of(db, member, SOCIAL_NETWORKS).await?;
    if member.access.can_manage_settings() || may(sections.rights(SOCIAL_NETWORKS)) {
        Ok(())
    } else {
        Err(sections::admins_only())
    }
}

/// What follows a write: the journal, and what is kept of the server. The bot
/// doesn't tell the open pages of it.
async fn record_write(
    engine: &AEngine,
    member: &InGuild,
    service: Service,
    action: &str,
    details: &str,
) {
    let entry = journal::Entry {
        module: service.name(),
        action: &format!("{} {action}", service.name()),
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(&engine.db, member, entry).await;
    forget_server_at_once(engine, &member.guild_id).await;
}

#[derive(Serialize)]
pub struct ShownSocialFollows<'a> {
    pub youtube: Vec<ShownYoutube<'a>>,
    pub twitch: Vec<ShownTwitch<'a>>,
    pub github: Vec<ShownGithub<'a>>,
    pub huggingface: Vec<ShownHuggingFace<'a>>,
}

/// `GET /social-follows`: everything the server follows, by service.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, &member, SOCIAL_NETWORKS)
        .await?
        .rights(SOCIAL_NETWORKS);
    if !member.access.can_manage_settings() && !rights.can_view {
        return Err(sections::closed(SOCIAL_NETWORKS));
    }
    // What a server follows posts in its own channels: nothing is shared
    // inside a network.
    let guild_id = member.guild_id.as_str();
    let (youtube, twitch, github, hugging_face) = tokio::try_join!(
        youtube::Entity::find()
            .filter(youtube::Column::GuildId.eq(guild_id))
            .all(db),
        twitch::Entity::find()
            .filter(twitch::Column::GuildId.eq(guild_id))
            .all(db),
        github::Entity::find()
            .filter(github::Column::GuildId.eq(guild_id))
            .order_by_asc(github::Column::CreatedAt)
            .all(db),
        hugging_face::Entity::find()
            .filter(hugging_face::Column::GuildId.eq(guild_id))
            .order_by_asc(hugging_face::Column::CreatedAt)
            .all(db),
    )?;
    let youtube: Vec<_> = youtube.iter().map(shown_youtube).collect();
    let twitch: Vec<_> = twitch.iter().map(shown_twitch).collect();
    let github: Vec<_> = github.iter().map(shown_github).collect();
    let hugging_face: Vec<_> = hugging_face.iter().map(shown_hugging_face).collect();
    let followed = ShownSocialFollows {
        youtube,
        twitch,
        github,
        huggingface: hugging_face,
    };
    Ok(Json(followed).into_response())
}
