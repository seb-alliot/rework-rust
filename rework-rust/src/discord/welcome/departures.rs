//! What follows a departure: the welcome of who leaves at once is taken back, then the
//! server says goodbye, to a bot too.
use runique::prelude::{AEngine, Arc, tokio, tracing};
use twilight_model::gateway::event::Event;

use super::{
    admission::ask_again,
    kept_messages, marks,
    newcomer::{Newcomer, departed},
    texts,
};
use base_bot::told::welcome::{self, Card, Departure};
use base_discord::{
    requests::{
        attached_files::AttachedFile,
        messages::{Mentions, Message, post_or_why},
    },
    server_content::server::Member,
};
use discord_shared::{failures::Failed, module::Heard, turns};
use entities_servers::welcome_config::Model as Settings;
use guild_raid_protection::arrivals;
use guild_welcome::messages;

struct Leaving {
    engine: AEngine,
    guild_id: String,
    member: Arc<Member>,
    settings: Settings,
}

pub async fn follow(heard: &Heard) -> Result<(), Failed> {
    let Event::MemberRemove(left) = &heard.event else {
        return Ok(());
    };
    let guild_id = left.guild_id.to_string();
    let user_id = left.user.id.to_string();
    let db = &heard.engine.db;
    let settings = messages::settings_of(db, &guild_id).await?;
    if settings.welcome_delete_on_leave {
        // A welcome being written is waited for, or it would stay.
        let _turn = turns::wait_for_turn(format!("welcome:{guild_id}:{user_id}")).await;
        kept_messages::take_back(db, &guild_id, &user_id).await?;
    }
    let is_told = settings.leave_enabled
        && settings
            .leave_channel_id
            .as_deref()
            .is_some_and(|id| !id.is_empty());
    // Turned away by this bot, they are known before they are noted: the kick comes first.
    if !is_told
        || arrivals::was_refused(&guild_id, &user_id).await
        || marks::was_refused(&heard.engine, &guild_id, &user_id).await
    {
        return Ok(());
    }
    let Some(member) = departed(&left.user) else {
        return Err(Failed::Undelivered("membre parti illisible"));
    };
    let leaving = Leaving {
        engine: heard.engine.clone(),
        guild_id,
        member: Arc::new(member),
        settings,
    };
    match welcome::departure(&leaving.guild_id, &user_id).await {
        Ok(departure) => leaving.say_goodbye(departure).await,
        Err(why) => {
            tracing::warn!(
                guild_id = leaving.guild_id,
                user_id,
                why,
                "départ en attente du bot TypeScript"
            );
            tokio::spawn(leaving.wait_for_answer());
        }
    }
    Ok(())
}

impl Leaving {
    async fn wait_for_answer(self) {
        let (guild_id, user_id) = (self.guild_id.as_str(), self.member.id());
        match ask_again(|| welcome::departure(guild_id, user_id)).await {
            Some(departure) => self.say_goodbye(departure).await,
            None => tracing::error!(guild_id, user_id, "bot TypeScript muet, départ non salué"),
        }
    }

    async fn say_goodbye(&self, departure: Departure) {
        let (engine, guild_id) = (&self.engine, self.guild_id.as_str());
        let user_id = self.member.id();
        // Their arrival may have been refused while the answer was waited for.
        if departure.is_refused || marks::was_refused(engine, guild_id, user_id).await {
            return;
        }
        let Some(leaver) = Newcomer::on(engine, guild_id, &self.member).await else {
            return;
        };
        let Some(channel_id) = leaver.channel(self.settings.leave_channel_id.as_deref()) else {
            return;
        };
        if !marks::claim_departure(engine, guild_id, user_id).await {
            return;
        }
        // The date of the account isn't said any more, as in the TypeScript bot.
        let text = self.settings.leave_message.replace("{user.created}", "");
        let text = texts::filled(&text, leaver.server(), &self.member, Some(departure.counts));
        let mut message = Message::text(text).notifying(Mentions::AsWritten);
        if self.settings.leave_image_enabled {
            let name = &self.member.user.username;
            match welcome::card(guild_id, user_id, name, Card::Leave).await {
                Ok(content) => message.files.push(AttachedFile {
                    name: "leave-card.png".to_string(),
                    content,
                }),
                // The goodbye leaves without it.
                Err(why) => tracing::warn!(guild_id, user_id, why, "carte de départ non dessinée"),
            }
        }
        if let Err(refusal) = post_or_why(channel_id, &message).await {
            tracing::warn!(%refusal, guild_id, user_id, channel_id, "départ non salué");
        }
    }
}
