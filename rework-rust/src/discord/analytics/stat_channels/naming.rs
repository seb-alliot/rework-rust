//! The names the counters of a server should have now.
use runique::{
    chrono_tz::Tz,
    prelude::{serde_json::Value, *},
    translation::Lang,
};

use super::{facts, figures::Figures, renaming::Shown};
use base_discord::{
    Refusal,
    server_content::server::{self, Server},
};
use base_scheduling::time_zones::zone_of;
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    language::{said, spoken},
};
use entities_servers::guild::{Column, Entity};
use guild_core::placeholders;
use guild_stat_channels::{
    clock::Clock,
    settings::{Counter, Name, StatChannels},
    words::{facts_in, put},
};

const LONGEST_NAME: usize = 100;

/// Renames each counter whose name is out of date, one after the other.
pub async fn rename_all(engine: &AEngine, guild_id: &str) -> Result<(), Failed> {
    let saved = search!(Entity => Id eq guild_id, StatsEnabled eq true)
        .into_select()
        .select_only()
        .columns([Column::StatsConfig, Column::Timezone, Column::Language])
        .into_tuple::<(Option<Value>, String, Option<String>)>()
        .one(&engine.db)
        .await?;
    let Some((Some(config), time_zone, language)) = saved else {
        return Ok(());
    };
    let chosen = StatChannels::read(&config);
    if chosen.counters.is_empty() {
        return Ok(());
    }
    let server = server::server(guild_id).await.map_err(Refusal::from)?;
    let Some(server) = &*server else {
        return Ok(());
    };
    let mut names = Names {
        engine,
        server,
        lang: spoken(language.as_deref(), server.preferred_locale.as_deref()),
        zone: zone_of(Some(&time_zone)),
        figures: Figures::of(engine, server),
        role: &chosen,
    };
    for counter in &chosen.counters {
        // One that fails doesn't keep the next from being renamed.
        if let Err(failure) = names.rename(counter).await {
            let channel_id = &counter.channel_id;
            tracing::warn!(%failure, guild_id, channel_id, "salon compteur non mis à jour");
        }
    }
    Ok(())
}

struct Names<'a> {
    engine: &'a AEngine,
    server: &'a Server,
    lang: Lang,
    zone: Tz,
    figures: Figures<'a>,
    /// Which role `{roleCount}` counts.
    role: &'a StatChannels,
}

impl Names<'_> {
    async fn rename(&mut self, counter: &Counter) -> Result<(), Failed> {
        let shown = Shown::find(self.server, &counter.channel_id).await;
        let Some(shown) = shown.map_err(Refusal::from)? else {
            return Ok(());
        };
        // A figure nobody can tell now: the name stays as it was, rather than showing 0.
        if let Some(name) = self.name_of(counter).await {
            shown.rename(&name).await.map_err(Refusal::from)?;
        }
        Ok(())
    }

    /// `None` when one of the figures it shows can't be read.
    async fn name_of(&mut self, counter: &Counter) -> Option<String> {
        let count = self.figures.read(&counter.counts).await?;
        let written = match &counter.name {
            Name::Written(name) => name.clone(),
            Name::Usual(text) => said(self.lang, text),
        };
        let clock = Clock {
            now: Utc::now().naive_utc(),
            zone: self.zone,
            lang: self.lang,
        };
        let mut name = clock.put_time(&written);
        for (words, fact) in facts_in(&name) {
            let value = facts::written(self.engine, self.server.id(), fact, self.lang).await;
            name = put(name, words, &value);
        }
        let role = self.role;
        for (words, figure) in role.figures_in(&name) {
            let value = self.figures.read(figure).await?;
            name = put(name, words, &value.to_string());
        }
        let name = counter.put_count(name, count);
        let name = placeholders::filled(&name, self.server, None);
        Some(cut_text(&name, LONGEST_NAME).to_string())
    }
}
