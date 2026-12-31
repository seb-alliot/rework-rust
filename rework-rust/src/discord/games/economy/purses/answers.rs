//! How the commands of the economy answer, and tell what they refuse.
use runique::prelude::*;

use base_discord::{
    requests::messages::{
        Message,
        components::{Accessory, Component, Text},
    },
    server_content::{emojis::Emojis, server},
};
use discord_game_screens::Seat;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::{embeds, panels},
    sending::calls::CommandCall,
};
use guild_progression::{
    players::{Member, Playing},
    refusals::Stopped,
};

/// What a command answers when nothing refuses it.
pub enum Said {
    ToAll(Message),
    /// Only who typed the command sees it.
    ToOne(Message),
}

/// A command writes what it does; refusals and failures are told the same way for all.
pub trait Answered {
    /// The title of what goes wrong, and what is told when nothing more precise can be.
    const FAILURE: (&'static str, &'static str);
    /// The refusals told under another title, each before its own.
    const TITLES: &'static [(&'static str, &'static str)] = &[];
    /// Whether it refuses in a panel (`errorContainer`) and not in an embed.
    const IN_PANEL: bool = false;

    fn answer(
        call: &CommandCall,
        seat: &Seat<'_>,
    ) -> impl Future<Output = Result<Said, Stopped>> + Send;

    /// What goes on once everybody read the answer.
    fn follow(_seat: &Seat<'_>) -> impl Future<Output = Result<(), Failed>> + Send {
        async { Ok(()) }
    }

    fn run(call: &CommandCall) -> impl Future<Output = Result<(), Failed>> + Send {
        async move {
            let why = match Seat::of_command(call).await {
                Ok(Some(seat)) => match Self::answer(call, &seat).await {
                    Ok(Said::ToAll(message)) => {
                        call.answer(&message).await?;
                        return Self::follow(&seat).await;
                    }
                    Ok(Said::ToOne(message)) => return call.answer_privately(&message).await,
                    Err(why) => why,
                },
                Ok(None) => return Err(Failed::Undelivered("commande tapée hors d'un serveur")),
                Err(error) => Stopped::Database(error),
            };
            Self::tell(call, why).await
        }
    }

    /// Tells who typed the command why nothing was done.
    fn tell(call: &CommandCall, why: Stopped) -> impl Future<Output = Result<(), Failed>> + Send {
        async move {
            let lang = call.lang;
            let (usual_title, usual) = Self::FAILURE;
            let (title, told) = match why {
                Stopped::Refused(refusal) => {
                    let own = Self::TITLES.iter().find(|(text, _)| *text == refusal.text);
                    let title = own.map_or(usual_title, |(_, title)| *title);
                    (title, said_with(lang, refusal.text, &refusal.values()))
                }
                Stopped::Database(error) => {
                    let failure = Failed::from(error);
                    let command = call.command.name.as_str();
                    tracing::error!(%failure, command, "commande de l'économie en échec");
                    let unexpected = Failed::Undelivered("").told();
                    let told = match failure.told() {
                        told if told == unexpected => said(lang, usual),
                        told => told.to_string(),
                    };
                    (usual_title, told)
                }
            };
            let title = said(lang, title);
            let message = if Self::IN_PANEL {
                panels::refusal(&Emojis::of_discord().await, &title, &told)
            } else {
                Message::embed(embeds::failure(lang, &title, told).await)
            };
            call.answer_privately(&message).await
        }
    }
}

/// What the commands ask of the server of who typed them.
pub trait AtServer {
    /// Somebody else who plays there.
    fn member<'a>(&'a self, user_id: &'a str) -> Member<'a>;

    /// Empty when Discord doesn't say it.
    fn server_name(&self) -> impl Future<Output = String> + Send;
}

impl AtServer for Seat<'_> {
    fn member<'a>(&'a self, user_id: &'a str) -> Member<'a> {
        Member {
            engine: self.engine(),
            guild_id: self.guild_id(),
            user_id,
            settings: self.settings(),
        }
    }

    async fn server_name(&self) -> String {
        let Ok(known) = server::server(self.guild_id()).await else {
            return String::new();
        };
        let name = (*known).as_ref().map(|server| server.name.clone());
        name.unwrap_or_default()
    }
}

/// A panel with its own footer, or none (`kotboContainer`).
pub struct Card {
    pub color: u32,
    pub title: String,
    /// The address of the picture beside the title.
    pub picture: Option<String>,
    pub parts: Vec<Component>,
    pub footer: Option<String>,
}

impl From<Card> for Message {
    fn from(card: Card) -> Self {
        let title = format!("### {}", card.title);
        let mut parts = vec![match card.picture {
            Some(url) => Component::section(vec![Text::new(title)], Accessory::thumbnail(url)),
            None => Component::text(title),
        }];
        parts.extend(card.parts);
        if let Some(footer) = card.footer {
            parts.push(Component::separator(false));
            parts.push(Component::text(format!("-# {footer}")));
        }
        Self::components(vec![Component::container(Some(card.color), parts)])
    }
}
