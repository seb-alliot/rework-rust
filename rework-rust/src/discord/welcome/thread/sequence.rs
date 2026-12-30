//! What the thread says, one message after the other, then its menu.
use runique::prelude::{Duration, Lang, Method, tokio, tracing};

use super::{presentation, webhook};
use crate::{newcomer::Newcomer, texts};
use base_discord::{
    DiscordError,
    requests::{
        api::change_at,
        checked_id,
        messages::{Mentions, Message, post_or_why},
        webhooks::{self, Appearance, WebhookKey},
    },
    server_content::emojis::Emojis,
};
use base_writing::sent_values::cut_text;
use discord_shared::failures::Failed;
use entities_servers::{
    welcome_menu_page::Model as Page, welcome_thread_config::Model as Settings,
    welcome_thread_step::Model as Step,
};
use guild_reaction_roles::{copy_of, menu_buttons::menu_named};

const MOST_STEPS: usize = 20;
const LONGEST_TEXT: usize = 2000;
/// In milliseconds, before a message.
const LEAST_DELAY: i32 = 250;
const LONGEST_DELAY: i32 = 120_000;
/// Discord shows that somebody writes for about ten seconds.
const TYPING: Duration = Duration::from_secs(8);

pub struct Walk {
    pub newcomer: Newcomer,
    /// Where the thread is: a webhook is a channel's.
    pub channel_id: String,
    pub thread_id: String,
    pub lang: Lang,
    pub settings: Settings,
    pub steps: Vec<Step>,
    pub pages: Vec<Page>,
}

impl Walk {
    pub async fn run(&self) -> Result<(), Failed> {
        let webhook = if self.steps.is_empty() {
            None
        } else {
            webhook::of_channel(&self.channel_id).await
        };
        for step in self.steps.iter().take(MOST_STEPS) {
            let delay = step.delay_ms.clamp(LEAST_DELAY, LONGEST_DELAY);
            self.wait(Duration::from_millis(u64::from(delay.unsigned_abs())))
                .await;
            self.say(webhook.as_ref(), step).await?;
        }
        if self.settings.menu_enabled {
            let menu = self.menu().await;
            if let Err(refusal) = post_or_why(&self.thread_id, &menu).await {
                tracing::warn!(%refusal, thread_id = self.thread_id, "menu d'accueil non envoyé");
            }
        }
        Ok(())
    }

    /// Waits, showing meanwhile that the bot writes when the server wants it.
    async fn wait(&self, delay: Duration) {
        if !self.settings.typing_enabled {
            tokio::time::sleep(delay).await;
            return;
        }
        let mut left = delay;
        while !left.is_zero() {
            // Shown or not, the message comes.
            if let Err(error) = show_typing(&self.thread_id).await {
                tracing::debug!(%error, thread_id = self.thread_id, "saisie non montrée");
            }
            let pause = Ord::min(left, TYPING);
            tokio::time::sleep(pause).await;
            left -= pause;
        }
    }

    async fn say(&self, webhook: Option<&WebhookKey>, step: &Step) -> Result<(), Failed> {
        let Some(message) = self.message_of(step).await? else {
            return Ok(());
        };
        if let Some(webhook) = webhook {
            let settings = &self.settings;
            let avatar = step.avatar_url.as_deref();
            let shown = Appearance {
                name: Some(step.name.as_deref().unwrap_or(&settings.webhook_name)),
                avatar_url: avatar.or(settings.webhook_avatar_url.as_deref()),
                thread_id: Some(&self.thread_id),
                keeps_embeds: true,
                ..Appearance::default()
            };
            match webhooks::send(webhook, &message, shown).await {
                Ok(_) => return Ok(()),
                Err(refusal) => {
                    webhook::forget(&self.channel_id);
                    tracing::warn!(%refusal, thread_id = self.thread_id, "webhook d'accueil en échec, le bot écrit lui-même");
                }
            }
        }
        if let Err(refusal) = post_or_why(&self.thread_id, &message).await {
            tracing::warn!(%refusal, thread_id = self.thread_id, "message d'accueil non envoyé");
        }
        Ok(())
    }

    /// The text of the step, with its menu of roles when it has one; `None` when there is
    /// nothing to say.
    async fn message_of(&self, step: &Step) -> Result<Option<Message>, Failed> {
        let newcomer = &self.newcomer;
        let (db, guild_id) = (&newcomer.engine.db, newcomer.guild_id.as_str());
        let text = self.filled(&step.content).await;
        let text = cut_text(&text, LONGEST_TEXT);
        let menu_id = step.role_menu_id.as_deref().filter(|id| !id.is_empty());
        let menu = match menu_id {
            Some(id) => menu_named(db, guild_id, id).await?,
            None => None,
        };
        let mut message = match menu {
            Some(menu) => copy_of(&menu, self.lang, &Emojis::of_discord().await),
            None if text.is_empty() => return Ok(None),
            None => Message::default(),
        };
        message.content = (!text.is_empty()).then(|| text.to_string());
        Ok(Some(
            message.notifying(Mentions::of_member(newcomer.user_id())),
        ))
    }

    async fn filled(&self, text: &str) -> String {
        let newcomer = &self.newcomer;
        let counts = texts::counts_for(&newcomer.guild_id, &[text]).await;
        texts::filled(text, newcomer.server(), &newcomer.member, counts)
    }

    async fn menu(&self) -> Message {
        let title = self.filled(&self.settings.embed_title).await;
        let description = self.filled(&self.settings.embed_description).await;
        let embed = presentation::embed_of(&self.settings, &title, &description);
        let rows = presentation::rows_of(&self.settings, &self.pages, self.lang);
        Message::embed(embed).with_components(rows)
    }
}

async fn show_typing(thread_id: &str) -> Result<(), DiscordError> {
    let path = format!("/channels/{}/typing", checked_id(thread_id)?);
    Ok(change_at(Method::POST, &path, "").await?)
}
