//! How a click is answered: two messages at the most by member, the public panel and a
//! single private one.
use std::sync::{
    Mutex, MutexGuard, OnceLock, PoisonError,
    atomic::{AtomicU64, Ordering},
};

use runique::{prelude::tracing, translation::Lang};
use twilight_model::channel::message::MessageFlags;

use base_discord::requests::messages::Message;
use discord_shared::{checks::failures::Failed, sending::calls::Call};

use super::asked::Asked;
use crate::{
    actions::write_questions,
    sub_panels::{
        Screen, Tab,
        kept::{self, ITS_MESSAGE, Kept},
        notice,
    },
};

/// The message acted on.
enum Source {
    /// The private one: every answer takes its place.
    SubPanel { message_id: String },
    /// That of everyone, which is left as it is: a private message opens beside it.
    PublicPanel,
    /// A question sent to the owner in private: the answer is written over it, and its
    /// buttons are closed.
    WriteQuestion {
        member_id: String,
        /// Discord never lets embeds take the place of containers.
        is_containers: bool,
    },
    /// Out of the channel, a private message or another channel.
    Elsewhere,
}

pub struct Answers<'a> {
    call: &'a Call,
    source: Source,
    channel_id: String,
    /// The door the action is under.
    way_back: Option<Tab>,
    /// That of the server, once known: a private message doesn't say it.
    lang: OnceLock<Lang>,
    /// Its place among the clicks: the private message of the last one is kept.
    place: u64,
    /// The last sentence told, for the journal, even when it didn't get there.
    last_told: Mutex<Option<String>>,
}

impl<'a> Answers<'a> {
    pub fn new(asked: &Asked<'a>, channel_id: &str, way_back: Option<Tab>) -> Self {
        static CLICKS: AtomicU64 = AtomicU64::new(0);

        Self {
            call: asked.call,
            source: Source::of(asked, channel_id),
            channel_id: channel_id.to_string(),
            way_back,
            lang: OnceLock::new(),
            place: CLICKS.fetch_add(1, Ordering::Relaxed),
            last_told: Mutex::default(),
        }
    }

    pub fn speak(&self, lang: Lang) {
        // Told once: the server doesn't change.
        self.lang.get_or_init(|| lang);
    }

    pub fn lang(&self) -> Lang {
        self.lang.get().copied().unwrap_or(self.call.lang)
    }

    /// Discord waits three seconds: to call before anything that takes time, but never
    /// before opening a form. Fails when it closed the interaction already: nothing is to
    /// be done then, they will click again.
    pub async fn acknowledge(&self) -> Result<(), Failed> {
        if self.call.has_begun() {
            return Ok(());
        }
        let acknowledged = match self.source {
            Source::Elsewhere => self.call.answer_later_privately().await,
            _ => self.call.update_later().await,
        };
        match acknowledged {
            Ok(()) => self.keep_its_message().await,
            Err(failure) if failure.is_expired() => return Err(failure),
            Err(failure) => {
                let channel_id = &self.channel_id;
                tracing::warn!(%failure, channel_id, "clic du panneau vocal non acquitté");
            }
        }
        Ok(())
    }

    /// Only once answered: a click that opens a form has no message to come back to.
    async fn keep_its_message(&self) {
        if let Source::SubPanel { message_id } = &self.source {
            self.keep(message_id, ITS_MESSAGE).await;
        }
    }

    /// Remembers the private message, and removes the one it leaves behind.
    async fn keep(&self, message_id: &str, reached_as: &str) {
        let shown = Kept::new(
            self.call.address().clone(),
            message_id,
            reached_as,
            self.place,
        );
        if let Some(left) = kept::keep(&self.channel_id, &self.call.user_id, shown) {
            left.remove().await;
        }
    }

    /// Shows `screen` in the private message of the member, with the way back to its door.
    /// Whatever it showed goes, a confirmation takes the place of what it confirms.
    pub async fn show(&self, screen: Screen) -> Result<(), Failed> {
        let told = screen.embeds.first();
        if let Some(told) = told.and_then(|embed| embed.description.clone()) {
            *self.last_told() = Some(told);
        }
        self.send(screen).await
    }

    /// [`Self::show`] for a question that follows an action: the journal keeps what was
    /// told of the action.
    pub async fn ask(&self, screen: Screen) {
        self.log_if_lost(self.send(screen).await);
    }

    async fn send(&self, mut screen: Screen) -> Result<(), Failed> {
        let rows = screen.rows_with_way_back(self.way_back, self.lang());
        let mut message = Message {
            embeds: screen.embeds,
            components: Some(rows),
            ..Message::default()
        };
        match &self.source {
            Source::SubPanel { .. } => {
                self.call.update(message).await?;
                self.keep_its_message().await;
                Ok(())
            }
            Source::PublicPanel => self.open(&message).await,
            Source::WriteQuestion {
                member_id,
                is_containers,
            } => {
                let channel_id = &self.channel_id;
                let closed = write_questions::buttons(member_id, channel_id, self.lang(), true);
                message.components = Some(vec![closed]);
                message.keeps_embeds = !is_containers;
                self.call.update(message).await
            }
            Source::Elsewhere if self.call.has_begun() => self.call.edit_answer(&message).await,
            Source::Elsewhere => self.call.answer_privately(&message).await,
        }
    }

    /// The new one first: they are never left without any.
    async fn open(&self, message: &Message) -> Result<(), Failed> {
        if !self.call.has_begun() {
            self.call.update_later().await?;
        }
        let message_id = self.call.follow_up_privately(message).await?;
        self.keep(&message_id, &message_id).await;
        Ok(())
    }

    /// Tells what came of an action. Lost, it doesn't make what was done a failure.
    pub async fn tell(&self, text: impl Into<String>) {
        self.log_if_lost(self.show(Screen::notice(text)).await);
    }

    /// Tells that nothing could be done. A question stays open: it can be answered again.
    pub async fn tell_failure(&self, text: String) {
        if !matches!(self.source, Source::WriteQuestion { .. }) {
            return self.tell(text).await;
        }
        let why = Message::embed(notice(text.clone()));
        *self.last_told() = Some(text);
        self.log_if_lost(self.call.answer_privately(&why).await);
    }

    fn log_if_lost(&self, sent: Result<(), Failed>) {
        if let Err(failure) = sent {
            let channel_id = &self.channel_id;
            tracing::warn!(%failure, channel_id, "réponse du panneau vocal non affichée");
        }
    }

    fn last_told(&self) -> MutexGuard<'_, Option<String>> {
        let told = self.last_told.lock();
        told.unwrap_or_else(PoisonError::into_inner)
    }

    pub fn told(&self) -> Option<String> {
        self.last_told().clone()
    }
}

impl Source {
    fn of(asked: &Asked<'_>, channel_id: &str) -> Self {
        let has_flag = |flag| {
            let flags = asked.message.and_then(|message| message.flags);
            flags.is_some_and(|flags| flags.contains(flag))
        };
        if asked.is_write_question() {
            return Self::WriteQuestion {
                member_id: asked.member_id.unwrap_or_default().to_string(),
                is_containers: has_flag(MessageFlags::IS_COMPONENTS_V2),
            };
        }
        let here = asked.call.channel_ids.first();
        match asked.message {
            Some(message) if here.is_some_and(|id| id == channel_id) => {
                if has_flag(MessageFlags::EPHEMERAL) {
                    Self::SubPanel {
                        message_id: message.id.to_string(),
                    }
                } else {
                    Self::PublicPanel
                }
            }
            _ => Self::Elsewhere,
        }
    }
}
