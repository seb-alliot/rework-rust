//! The panels the bot left in the channels, written again in the language it speaks now
//! (`apps/bot/src/services/core/panelRerenderService.ts`). Those it shows as an answer
//! are drawn at each opening: they have nothing to write again.
use runique::prelude::{serde_json::Value, *};
use serde::Serializer;

use base_database::db::read_column;
use base_redis::asked_of_bot;
use base_web::response::Failure;
use entities_community_life::reaction_role_menu;
use entities_servers::{guild, temp_voice_channel};
use guild_moderation::regulation::publication;
use guild_reaction_roles::write_menu_again;
use guild_tickets::panel::send_panel;

pub struct Outcome {
    /// The end of its text: `languages_rerender_panel_{panel}`.
    pub panel: &'static str,
    pub became: Became,
}

pub enum Became {
    /// So many messages.
    Written(usize),
    /// There was none on the server.
    Absent,
    /// For this reason.
    Failed(String),
}

pub struct Report(pub Vec<Outcome>);

impl Report {
    pub fn written(&self) -> usize {
        self.count(|became| matches!(became, Became::Written(_)))
    }

    pub fn failed(&self) -> usize {
        self.count(|became| matches!(became, Became::Failed(_)))
    }

    fn count(&self, is_so: impl Fn(&Became) -> bool) -> usize {
        self.0.iter().filter(|one| is_so(&one.became)).count()
    }
}

/// How many kinds of panels, as the pages tell them.
impl Serialize for Report {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Counts {
            updated: usize,
            skipped: usize,
            failed: usize,
        }

        let (updated, failed) = (self.written(), self.failed());
        let counts = Counts {
            updated,
            skipped: self.0.len() - updated - failed,
            failed,
        };
        counts.serialize(serializer)
    }
}

/// One after the other: a panel that can't be written doesn't stop the others.
pub async fn write_again(engine: &AEngine, guild_id: &str) -> Result<Report, DbErr> {
    let outcome = |panel, became| Outcome { panel, became };
    Ok(Report(vec![
        outcome("regulation", rules(engine, guild_id).await?),
        outcome("tickets", tickets(engine, guild_id).await?),
        outcome("reactionRoles", role_menus(engine, guild_id).await?),
        outcome("tempVoice", voice_channels(engine, guild_id).await?),
    ]))
}

/// Whether the server filled this column.
async fn has(engine: &AEngine, guild_id: &str, column: guild::Column) -> Result<bool, DbErr> {
    let filled: Option<Option<String>> =
        read_column::<guild::Entity, _>(&engine.db, column, (guild::Column::Id, guild_id)).await?;
    Ok(filled.flatten().is_some_and(|value| !value.is_empty()))
}

async fn rules(engine: &AEngine, guild_id: &str) -> Result<Became, DbErr> {
    if !has(engine, guild_id, guild::Column::RegulationMessageId).await? {
        return Ok(Became::Absent);
    }
    Ok(match publication::write(engine, guild_id).await {
        Ok(published) => Became::Written(published.message_ids.len().max(1)),
        Err(failure) => failed(guild_id, "règlement", failure),
    })
}

async fn tickets(engine: &AEngine, guild_id: &str) -> Result<Became, DbErr> {
    if !has(engine, guild_id, guild::Column::TicketChannelId).await? {
        return Ok(Became::Absent);
    }
    Ok(match send_panel(engine, guild_id, None).await {
        Ok(()) => Became::Written(1),
        Err(error) => {
            tracing::warn!(%error, guild_id, "panneau des tickets non republié");
            Became::Failed(error.to_string())
        }
    })
}

async fn role_menus(engine: &AEngine, guild_id: &str) -> Result<Became, DbErr> {
    let menus = search!(reaction_role_menu::Entity => GuildId eq guild_id)
        .all(&engine.db)
        .await?;
    let mut written = 0;
    let mut last = Became::Absent;
    for menu in &menus {
        match write_menu_again(engine, menu).await {
            Ok(()) => written += 1,
            Err(failure) => last = failed(guild_id, "menu de rôles", failure),
        }
    }
    Ok(if written > 0 {
        Became::Written(written)
    } else {
        last
    })
}

async fn voice_channels(engine: &AEngine, guild_id: &str) -> Result<Became, DbErr> {
    redraw_voice_channels(engine, guild_id);
    // Its answer isn't waited for: the open channels are counted in the database.
    let open = search!(temp_voice_channel::Entity => GuildId eq guild_id)
        .count(&engine.db)
        .await?;
    Ok(match usize::try_from(open) {
        Ok(0) | Err(_) => Became::Absent,
        Ok(open) => Became::Written(open),
    })
}

/// Asks the bot, which alone remembers the open channels, to draw their panels again.
pub fn redraw_voice_channels(engine: &AEngine, guild_id: &str) {
    const LONGEST: Duration = Duration::from_secs(30);
    let (engine, guild_id) = (engine.clone(), guild_id.to_string());
    tokio::spawn(async move {
        const ASKED: &str = "temp_voice_redraw";
        let asked = asked_of_bot::ask(
            &engine,
            "auto_thread",
            ASKED,
            &guild_id,
            Value::Null,
            LONGEST,
        );
        if let Err(error) = asked.await {
            tracing::warn!(?error, guild_id, "panneaux des vocaux non redessinés");
        }
    });
}

fn failed(guild_id: &str, panel: &str, failure: Failure) -> Became {
    let why = failure.said().unwrap_or_else(|| "?".to_string());
    tracing::warn!(why, guild_id, panel, "panneau non republié");
    Became::Failed(why)
}
