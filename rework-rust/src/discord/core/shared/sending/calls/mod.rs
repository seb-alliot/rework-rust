//! What somebody does with the bot, whatever it is: who they are, where, and the
//! answers to it.
mod address;
mod command;
mod component;
mod form;
mod options;

use std::sync::atomic::{AtomicBool, Ordering};

use runique::{
    prelude::{AEngine, serde_json, tracing},
    translation::Lang,
};
use twilight_model::{
    application::interaction::{Interaction, InteractionData, InteractionDataResolved},
    channel::{Message as Shown, message::MessageFlags},
    guild::{PartialMember, Permissions},
    user::User,
};

pub use self::{
    address::{InteractionAddress, SuggestedNumber, Suggestion},
    command::CommandCall,
    component::ComponentCall,
    form::FormCall,
    options::ChosenMember,
};
use crate::{
    checks::failures::Failed,
    language::{closest, said, spoken},
    screens::forms::Form,
    server::{progression::Place, server_settings::ServerSettings},
};
use base_discord::{
    requests::messages::{
        Message,
        components::{Button, Component},
    },
    server_content::server::{self, Member},
};

const SUPPORT_SERVER: &str = "https://discord.gg/Anh9ed9WRz";

pub struct Call {
    pub engine: AEngine,
    pub user: User,
    pub user_id: String,
    /// `None` in a private message, like all that is of a server.
    pub member: Option<PartialMember>,
    pub guild_id: Option<String>,
    /// `None` too for a server the database doesn't know.
    pub settings: Option<ServerSettings>,
    /// The language of the server, which the answers are in.
    pub lang: Lang,
    /// The channel, then the one it is a thread of.
    pub channel_ids: Vec<String>,
    /// The channel of the thread, or the category of the channel.
    parent_id: Option<String>,
    is_in_thread: bool,
    pub role_ids: Vec<String>,
    /// Administers the server.
    pub is_privileged: bool,
    user_locale: Option<String>,
    address: InteractionAddress,
    /// Whether the message acted on is made of containers: Discord then refuses it a
    /// plain text.
    is_over_containers: bool,
    is_delayed: AtomicBool,
    is_answered: AtomicBool,
}

impl Call {
    /// The call, what is asked, and the message it was asked from. `None` for what
    /// asks nothing.
    pub async fn read(
        engine: AEngine,
        interaction: Interaction,
    ) -> Option<(Self, InteractionData, Option<Shown>)> {
        let address = InteractionAddress::new(
            &interaction.id.to_string(),
            &interaction.application_id.to_string(),
            &interaction.token,
        )
        .ok()?;
        let user = interaction.author()?.clone();
        let asked = interaction.data?;
        let guild_id = interaction.guild_id.map(|id| id.to_string());
        let settings = match &guild_id {
            Some(guild_id) => ServerSettings::read(&engine, guild_id)
                .await
                .unwrap_or_else(|error| {
                    tracing::warn!(%error, guild_id, "réglages du serveur illisibles");
                    None
                }),
            None => None,
        };
        let chosen = settings.as_ref().and_then(|row| row.language.as_deref());
        // Without a server, it is the member's own that is spoken.
        let declared = match &guild_id {
            Some(_) => interaction.guild_locale.as_deref(),
            None => interaction.locale.as_deref(),
        };
        let lang = spoken(chosen, declared);
        let member = interaction.member;
        let permissions = member.as_ref().and_then(|member| member.permissions);
        let roles = member.iter().flat_map(|member| &member.roles);
        let channel = interaction.channel;
        let is_in_thread = channel
            .as_ref()
            .is_some_and(|channel| channel.kind.is_thread());
        let parent = channel.as_ref().and_then(|channel| channel.parent_id);
        let message = interaction.message;
        let flags = message.as_ref().and_then(|message| message.flags);
        let call = Self {
            lang,
            user_id: user.id.to_string(),
            user,
            guild_id,
            settings,
            channel_ids: channel
                .map(|channel| channel.id)
                .into_iter()
                .chain(parent.filter(|_| is_in_thread))
                .map(|id| id.to_string())
                .collect(),
            parent_id: parent.map(|id| id.to_string()),
            is_in_thread,
            role_ids: roles.map(|id| id.to_string()).collect(),
            is_privileged: permissions.is_some_and(|permissions| {
                permissions.intersects(Permissions::ADMINISTRATOR | Permissions::MANAGE_GUILD)
            }),
            member,
            user_locale: interaction.locale,
            address,
            is_over_containers: flags
                .is_some_and(|flags| flags.contains(MessageFlags::IS_COMPONENTS_V2)),
            is_delayed: AtomicBool::new(false),
            is_answered: AtomicBool::new(false),
            engine,
        };
        Some((call, asked, message))
    }

    /// Whether another bot serves this server: one of its own, or a white label.
    pub fn is_served_elsewhere(&self) -> bool {
        let settings = self.settings.as_ref();
        settings.is_some_and(|settings| settings.instance_id.is_some())
    }

    /// Where it happens.
    pub fn place(&self) -> Option<Place<'_>> {
        Some(Place {
            channel_id: self.channel_ids.first()?,
            parent_id: self.parent_id.as_deref(),
            is_thread: self.is_in_thread,
        })
    }

    /// The member as Discord describes one everywhere else: as they are at this instant,
    /// without asking for them again.
    pub fn described_member(&self) -> Option<Member> {
        let described = serde_json::to_value(self.member.as_ref()?).ok()?;
        serde_json::from_value(described).ok()
    }

    /// The name the server sees.
    pub fn shown_name(&self) -> &str {
        let nick = self
            .member
            .as_ref()
            .and_then(|member| member.nick.as_deref());
        shown_name(nick, &self.user)
    }

    /// The name of the server it comes from; `None` outside one, or Discord out of reach.
    pub async fn server_name(&self) -> Option<String> {
        let server = server::server(self.guild_id.as_deref()?).await.ok()?;
        server.as_ref().as_ref().map(|server| server.name.clone())
    }

    /// The language of their Discord, as it writes it: `en-US`.
    pub fn user_locale(&self) -> Option<&str> {
        self.user_locale.as_deref()
    }

    /// The account's name, with the number the old ones still have.
    pub fn user_tag(&self) -> String {
        tag_of(&self.user)
    }

    /// Answers for the whole channel to see.
    pub async fn answer(&self, message: &Message) -> Result<(), Failed> {
        self.say(message, false).await
    }

    /// Answers so that only who asked sees it.
    pub async fn answer_privately(&self, message: &Message) -> Result<(), Failed> {
        self.say(message, true).await
    }

    /// The first answer, else another message after it.
    async fn say(&self, message: &Message, is_private: bool) -> Result<(), Failed> {
        if self.has_begun() {
            self.address.follow_up(message, is_private).await?;
        } else {
            self.address.answer(message, is_private).await?;
        }
        self.is_answered.store(true, Ordering::Relaxed);
        Ok(())
    }

    /// Another private message after what was begun; gives its identifier.
    pub async fn follow_up_privately(&self, message: &Message) -> Result<String, Failed> {
        let message_id = self.address.follow_up(message, true).await?;
        self.is_answered.store(true, Ordering::Relaxed);
        Ok(message_id)
    }

    /// Where it is answered, to come back to one of its messages later.
    pub fn address(&self) -> &InteractionAddress {
        &self.address
    }

    /// Shows that the bot is thinking.
    pub async fn answer_later(&self) -> Result<(), Failed> {
        self.think(false).await
    }

    /// The same, only for who asked: the answer will be private too.
    pub async fn answer_later_privately(&self) -> Result<(), Failed> {
        self.think(true).await
    }

    async fn think(&self, is_private: bool) -> Result<(), Failed> {
        self.address.answer_later(is_private).await?;
        self.is_delayed.store(true, Ordering::Relaxed);
        Ok(())
    }

    /// The answer promised by [`Self::answer_later`], or another over the one given.
    pub async fn edit_answer(&self, message: &Message) -> Result<(), Failed> {
        self.address.edit_answer(message).await?;
        self.is_answered.store(true, Ordering::Relaxed);
        Ok(())
    }

    /// [`Self::edit_answer`]; gives the identifier of the answer.
    pub async fn edit_answer_and_locate(&self, message: &Message) -> Result<String, Failed> {
        let message_id = self.address.edit_answer_and_locate(message).await?;
        self.is_answered.store(true, Ordering::Relaxed);
        Ok(message_id)
    }

    /// Writes over the message whose button or menu was used.
    pub async fn update(&self, mut message: Message) -> Result<(), Failed> {
        if self.is_over_containers
            && message.embeds.is_empty()
            && let Some(text) = message.content.take()
        {
            let parts = message.components.get_or_insert_default();
            parts.insert(0, Component::text(text));
        }
        if self.has_begun() {
            return self.edit_answer(&message).await;
        }
        self.address.update(&message).await?;
        self.is_answered.store(true, Ordering::Relaxed);
        Ok(())
    }

    /// Tells Discord that the message will change, without showing anything;
    /// [`Self::update`] then changes it.
    pub async fn update_later(&self) -> Result<(), Failed> {
        self.address.update_later().await?;
        self.is_delayed.store(true, Ordering::Relaxed);
        Ok(())
    }

    /// Opens a form. Only as the first answer, and never after a form.
    pub async fn open_form(&self, form: &Form) -> Result<(), Failed> {
        self.address.open_form(form).await?;
        self.is_answered.store(true, Ordering::Relaxed);
        Ok(())
    }

    /// What may complete the option being typed.
    pub async fn suggest(&self, suggestions: &[Suggestion]) -> Result<(), Failed> {
        self.address.suggest(suggestions).await?;
        self.is_answered.store(true, Ordering::Relaxed);
        Ok(())
    }

    /// Whether Discord was given an answer, or told to wait for one.
    pub fn has_begun(&self) -> bool {
        self.is_delayed.load(Ordering::Relaxed) || self.is_answered.load(Ordering::Relaxed)
    }

    /// Tells the member why nothing came, unless they have their answer, with the way to
    /// the support server in their own language.
    pub async fn tell_failure(&self, failure: &Failed) -> Result<(), Failed> {
        if self.is_answered.load(Ordering::Relaxed) {
            return Ok(());
        }
        let lang = closest(self.user_locale.as_deref());
        let support = Button::link(SUPPORT_SERVER, said(lang, "help_btn_support"));
        let message = Message::text(format!("❌ {}", failure.told()))
            .with_components(vec![Component::buttons(vec![support])]);
        self.answer_privately(&message).await
    }
}

/// Whether one of the accounts `chosen` in a menu is a bot.
fn has_bot_among(resolved: Option<&InteractionDataResolved>, chosen: &[String]) -> bool {
    let users = resolved.into_iter().flat_map(|known| known.users.values());
    users
        .filter(|user| user.bot)
        .any(|bot| chosen.contains(&bot.id.to_string()))
}

/// The name a server sees: the nickname, else the name chosen for the account.
pub fn shown_name<'a>(nick: Option<&'a str>, user: &'a User) -> &'a str {
    nick.or(user.global_name.as_deref()).unwrap_or(&user.name)
}

/// The name of an account, with the number the old ones still have.
pub fn tag_of(user: &User) -> String {
    match user.discriminator {
        0 => user.name.clone(),
        number => format!("{}#{number:04}", user.name),
    }
}
