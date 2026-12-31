//! What follows an arrival, in the order of `welcomeGoodbye.module.ts`: the roles, the
//! clan, the message, the thread, then the events that waited for that many members.
use runique::prelude::{AEngine, Arc, tokio, tracing};
use twilight_model::gateway::event::Event;

use super::{
    admission::ask_again, greeting::greet, joined_roles, marks, newcomer::Newcomer, thread,
};
use base_bot::told::welcome::{self, Arrived};
use base_discord::server_content::server::Member;
use discord_shared::{
    checks::failures::Failed, messages::described::AsDescribed, module::Heard, turns,
};
use guild_raid_protection::arrivals::admitted;
use guild_welcome::messages;
use guild_welcome_experiments::version_for;

struct Arrival {
    engine: AEngine,
    guild_id: String,
    member: Arc<Member>,
}

pub async fn follow(heard: &Heard) -> Result<(), Failed> {
    let Event::MemberAdd(add) = &heard.event else {
        return Ok(());
    };
    let Some(member) = add.member.as_described() else {
        return Err(Failed::Undelivered("membre arrivé illisible"));
    };
    let arrival = Arrival {
        engine: heard.engine.clone(),
        guild_id: add.guild_id.to_string(),
        member: Arc::new(member),
    };
    let (engine, guild_id) = (&arrival.engine, arrival.guild_id.as_str());
    if !admitted(engine, guild_id, &arrival.member).await {
        marks::remember_refusal(engine, guild_id, arrival.member.id()).await;
        return Ok(());
    }
    match arrival.ask().await {
        Ok(arrived) => Box::pin(arrival.go_on(arrived)).await,
        Err(why) => {
            tracing::warn!(
                guild_id = arrival.guild_id,
                user_id = arrival.member.id(),
                why,
                "arrivée en attente du bot TypeScript"
            );
            // It may take minutes: the other events don't wait for it.
            tokio::spawn(arrival.wait_for_answer());
        }
    }
    Ok(())
}

impl Arrival {
    async fn ask(&self) -> Result<Arrived, String> {
        welcome::arrived(&self.guild_id, self.member.id()).await
    }

    async fn wait_for_answer(self) {
        let (guild_id, user_id) = (self.guild_id.as_str(), self.member.id());
        match ask_again(|| self.ask()).await {
            Some(arrived) => Box::pin(self.go_on(arrived)).await,
            None => {
                tracing::error!(
                    guild_id,
                    user_id,
                    "bot TypeScript muet, membre non accueilli"
                );
            }
        }
    }

    async fn go_on(&self, arrived: Arrived) {
        if !arrived.is_here {
            return;
        }
        let (engine, guild_id) = (&self.engine, self.guild_id.as_str());
        let user_id = self.member.id();
        let turn = turns::wait_for_turn(format!("welcome:{guild_id}:{user_id}")).await;
        marks::forget_last_stay(engine, guild_id, user_id).await;
        let joined_at = self.member.joined_at.as_deref().unwrap_or("0");
        if !marks::claim_arrival(engine, guild_id, user_id, joined_at).await {
            return;
        }

        let newcomer = Newcomer::on(engine, guild_id, &self.member).await;
        if self.member.user.bot {
            // A bot gets its own roles, and nothing else of the welcome.
            if let Some(newcomer) = &newcomer {
                joined_roles::give_to_bot(newcomer).await;
            }
            return;
        }
        let settings = match messages::settings_of(&engine.db, guild_id).await {
            Ok(settings) => Some(settings),
            Err(error) => {
                tracing::error!(%error, guild_id, user_id, "réglages d'accueil illisibles");
                None
            }
        };
        if let (Some(newcomer), Some(settings)) = (&newcomer, &settings) {
            joined_roles::give_to_member(newcomer, settings).await;
        }
        if let Err(why) = welcome::give_clan(guild_id, user_id).await {
            tracing::error!(guild_id, user_id, why, "clan d'arrivée non demandé");
        }
        if let Some(newcomer) = &newcomer {
            // Only for who is greeted: the test would count the others.
            let version = version_for(&engine.db, guild_id, user_id).await;
            if let Some(settings) = &settings {
                greet(newcomer, settings, version.as_ref(), arrived.counts).await;
            }
            // A goodbye waits for the message only, not for what follows.
            drop(turn);
            let has_thread = version.is_none_or(|version| version.thread_enabled != Some(false));
            if has_thread && let Err(failure) = thread::open(newcomer).await {
                tracing::error!(%failure, guild_id, user_id, "fil d'accueil non ouvert");
            }
        }
        if let Err(why) = welcome::check_member_count(guild_id).await {
            tracing::error!(
                guild_id,
                why,
                "événements attendant ce nombre de membres non vérifiés"
            );
        }
    }
}
