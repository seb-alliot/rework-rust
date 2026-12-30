//! A command somebody typed, and the answers to it.
use std::sync::atomic::{AtomicBool, Ordering};

use runique::prelude::*;
use runique::translation::Lang;
use twilight_model::{
    application::interaction::{
        Interaction, InteractionData,
        application_command::{CommandData, CommandDataOption, CommandOptionValue},
    },
    guild::Permissions,
    user::User,
};

use super::{
    failures::Failed,
    language::{closest, said, spoken},
    server_settings::ServerSettings,
};
use base_discord::requests::{
    interactions::InteractionAddress,
    messages::{
        Message,
        components::{Button, Component},
    },
};

const SUPPORT_SERVER: &str = "https://discord.gg/Anh9ed9WRz";
const LONGEST_LABEL: usize = 100;

pub struct CommandCall {
    pub engine: AEngine,
    pub command: CommandData,
    pub user: User,
    pub user_id: String,
    /// `None` in a private message.
    pub guild_id: Option<String>,
    /// `None` too for a server the database doesn't know.
    pub settings: Option<ServerSettings>,
    /// The language of the server, which the answers are in.
    pub lang: Lang,
    /// The channel, then the one it is a thread of.
    pub channel_ids: Vec<String>,
    pub role_ids: Vec<String>,
    /// Administers the server.
    pub is_privileged: bool,
    user_locale: Option<String>,
    address: InteractionAddress,
    is_delayed: AtomicBool,
    is_answered: AtomicBool,
}

impl CommandCall {
    /// `None` for what isn't a command.
    pub async fn read(engine: AEngine, interaction: Interaction) -> Option<Self> {
        let address = InteractionAddress::new(
            &interaction.id.to_string(),
            &interaction.application_id.to_string(),
            &interaction.token,
        )
        .ok()?;
        let user = interaction.author()?.clone();
        let Some(InteractionData::ApplicationCommand(command)) = interaction.data else {
            return None;
        };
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
        let member = interaction.member;
        let permissions = member.as_ref().and_then(|member| member.permissions);
        let roles = member.into_iter().flat_map(|member| member.roles);
        let channel = interaction.channel;
        let parent = channel
            .as_ref()
            .filter(|channel| channel.kind.is_thread())
            .and_then(|thread| thread.parent_id);
        Some(Self {
            lang: spoken(chosen, interaction.guild_locale.as_deref()),
            command: *command,
            user_id: user.id.to_string(),
            user,
            guild_id,
            settings,
            channel_ids: channel
                .map(|channel| channel.id)
                .into_iter()
                .chain(parent)
                .map(|id| id.to_string())
                .collect(),
            role_ids: roles.map(|id| id.to_string()).collect(),
            is_privileged: permissions.is_some_and(|permissions| {
                permissions.intersects(Permissions::ADMINISTRATOR | Permissions::MANAGE_GUILD)
            }),
            user_locale: interaction.locale,
            address,
            is_delayed: AtomicBool::new(false),
            is_answered: AtomicBool::new(false),
            engine,
        })
    }

    /// Shows that the bot is thinking.
    pub async fn answer_later(&self) -> Result<(), Failed> {
        self.address.answer_later().await?;
        self.is_delayed.store(true, Ordering::Relaxed);
        Ok(())
    }

    /// The answer promised by [`Self::answer_later`].
    pub async fn edit_answer(&self, message: &Message) -> Result<(), Failed> {
        self.address.edit_answer(message).await?;
        self.is_answered.store(true, Ordering::Relaxed);
        Ok(())
    }

    /// Answers so that only who asked sees it.
    pub async fn answer_privately(&self, message: &Message) -> Result<(), Failed> {
        if self.is_delayed.load(Ordering::Relaxed) || self.is_answered.load(Ordering::Relaxed) {
            self.address.follow_up(message, true).await?;
        } else {
            self.address.answer(message, true).await?;
        }
        self.is_answered.store(true, Ordering::Relaxed);
        Ok(())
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

    /// The command with its group and its subcommand: `ticket open`.
    pub fn label(&self) -> String {
        let mut label = self.command.name.clone();
        let mut options = self.command.options.as_slice();
        while let [option] = options
            && let CommandOptionValue::SubCommand(inside)
            | CommandOptionValue::SubCommandGroup(inside) = &option.value
        {
            label.push(' ');
            label.push_str(&option.name);
            options = inside;
        }
        label.chars().take(LONGEST_LABEL).collect()
    }

    /// What was typed after the command, for the journal; empty when nothing was.
    pub fn arguments(&self) -> String {
        listed(&self.command.options, " | ")
    }

    /// The account's name, with the number the old ones still have.
    pub fn user_tag(&self) -> String {
        match self.user.discriminator {
            0 => self.user.name.clone(),
            number => format!("{}#{number:04}", self.user.name),
        }
    }
}

fn listed(options: &[CommandDataOption], between: &str) -> String {
    let options: Vec<String> = options.iter().map(written).collect();
    options.join(between)
}

fn written(option: &CommandDataOption) -> String {
    let name = &option.name;
    let value = match &option.value {
        CommandOptionValue::SubCommand(inside) | CommandOptionValue::SubCommandGroup(inside) => {
            return format!("{name} ({})", listed(inside, ", "));
        }
        CommandOptionValue::Attachment(id) => id.to_string(),
        CommandOptionValue::Boolean(value) => value.to_string(),
        CommandOptionValue::Channel(id) => id.to_string(),
        CommandOptionValue::Focused(value, _) | CommandOptionValue::String(value) => value.clone(),
        CommandOptionValue::Integer(value) => value.to_string(),
        CommandOptionValue::Mentionable(id) => id.to_string(),
        CommandOptionValue::Number(value) => value.to_string(),
        CommandOptionValue::Role(id) => id.to_string(),
        CommandOptionValue::User(id) => id.to_string(),
    };
    format!("{name}: {value}")
}
