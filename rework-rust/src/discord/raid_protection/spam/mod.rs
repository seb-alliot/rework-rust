//! The anti-spam: each message is weighed with what its author just did, then kept for the
//! staff, removed or sanctioned as the server chose. A server that only watches sees what
//! would have been done.
// Bot: spam/index.ts.
mod activity;
mod alert;
mod public_message;
mod sanction;
pub mod settings;
mod trust;

use runique::{
    prelude::{Arc, Utc, tokio, tracing},
    translation::Lang,
};
use twilight_model::gateway::event::Event;

use base_discord::{
    rights::permissions::MANAGE_MESSAGES,
    server_content::server::{Member, Server},
};
use discord_automod::message_filters::{mentions, posted::Posted};
use discord_shared::module::Heard;
use entities_protection::spam_detection_config::Model as Settings;
use guild_automod::rule_simulation::is_covered;
use guild_raid_protection::spam::{
    judgement::{Action, Judged, Verdict, Written, judge, normal_form::normal_form},
    new_sample::{self, NewSample},
};

/// A message the server does something about.
struct Caught<'a> {
    posted: &'a Posted<'a>,
    settings: &'a Settings,
    verdict: &'a Verdict,
    action: Action,
    lang: Lang,
}

impl Caught<'_> {
    /// What weighed the most, in a few words.
    fn main_reasons(&self) -> String {
        let strongest = self.verdict.signals.iter().take(3);
        let labels: Vec<&str> = strongest.map(|signal| signal.label.as_str()).collect();
        labels.join(", ")
    }
}

/// Weighs a message, and does what the server chose for its score.
pub async fn judge_message(posted: &Posted<'_>, settings: &Settings) {
    let message = posted.message;
    let is_empty = message.content.is_empty() && message.attachments.is_empty();
    if is_empty || is_exempt(posted.server, posted.channel_id, posted.author, settings) {
        return;
    }
    let lang = posted.lang().await;
    let verdict = weigh(posted, settings, lang).await;
    let Some(action) = Action::reached(verdict.score, settings) else {
        return;
    };
    let caught = Caught {
        posted,
        settings,
        verdict: &verdict,
        action,
        lang,
    };
    // A message only kept would fill the journal without anything to decide.
    let is_told = action != Action::Log;
    let is_sanctioned = is_told && !settings.shadow_mode;
    tokio::join!(
        keep_sample(&caught),
        async {
            if is_told {
                alert::send(&caught).await;
            }
        },
        async {
            if is_sanctioned {
                sanction::give(&caught).await;
            }
        },
    );
}

/// Whoever may remove the messages of others isn't watched.
fn is_exempt(server: &Server, channel_id: &str, author: &Member, settings: &Settings) -> bool {
    let free_channels = settings.bypass_channel_ids.as_deref().unwrap_or_default();
    let free_roles = settings.bypass_role_ids.as_deref().unwrap_or_default();
    is_covered(server, channel_id, free_channels)
        || free_roles.iter().any(|id| author.has_role(id))
        || server.grants(author, MANAGE_MESSAGES)
}

async fn weigh(posted: &Posted<'_>, settings: &Settings, lang: Lang) -> Verdict {
    let (db, guild_id, message) = (&posted.engine.db, posted.guild_id, posted.message);
    let written = Arc::new(Written {
        at: Utc::now().timestamp_millis(),
        channel_id: posted.channel_id.to_string(),
        normal_form: normal_form(&message.content),
        has_file: !message.attachments.is_empty(),
    });
    let (trust, weights) = tokio::join!(
        trust::of_author(posted, written.at),
        settings::weights_of(db, guild_id),
    );
    // Read and noted at once: two messages sent together see each other.
    let before = activity::note_message(guild_id, posted.author.id(), Arc::clone(&written));
    let judged = Judged {
        message: &written,
        content: &message.content,
        mentions: mentions(posted),
        notifies_everyone: message.mention_everyone,
        before: &before,
        trust: &trust,
        settings,
        lang,
    };
    judge(&judged, &weights)
}

/// A sample not kept changes nothing for the member.
async fn keep_sample(caught: &Caught<'_>) {
    let posted = caught.posted;
    let sample = NewSample {
        guild_id: posted.guild_id,
        channel_id: posted.channel_id,
        message_id: &posted.message.id.to_string(),
        user_id: posted.author.id(),
        content: &posted.message.content,
        verdict: caught.verdict,
        action: caught.action,
        is_shadow: caught.settings.shadow_mode,
    };
    if let Err(error) = new_sample::keep(&posted.engine.db, sample).await {
        let guild_id = posted.guild_id;
        tracing::warn!(%error, guild_id, "échantillon de l'anti-spam non gardé");
    }
}

/// Somebody types: a long message sent without it wasn't typed.
pub fn on_typing(heard: &Heard) {
    let (Some(guild_id), Event::TypingStart(typing)) = (&heard.guild_id, &heard.event) else {
        return;
    };
    let member = typing.member.as_ref();
    if !member.is_some_and(|member| member.user.bot) {
        activity::note_typing(guild_id, &typing.user_id.to_string());
    }
}
