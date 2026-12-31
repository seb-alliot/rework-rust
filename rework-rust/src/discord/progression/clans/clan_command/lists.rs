//! The clans of the server, their ranking of the season and one of them.
use std::cmp::Reverse;

use runique::prelude::*;

use super::FRENCH;
use base_database::db::now;
use base_discord::{
    requests::messages::{Embed, Message},
    server_content::{emojis::Emojis, server},
};
use base_redis::role_sizes;
use base_writing::format::{grouped_number, iso_date};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::{
        panels::{PRIMARY, WARNING},
        ranks::place,
    },
    sending::calls::CommandCall,
};
use entities_community_life::{clan, clan_member_contribution as contribution};
use guild_clans::overview::{clans_of, points_of_clans};
use guild_progression::clans::WHOLE_CLAN;

pub struct Page<'a> {
    pub call: &'a CommandCall,
    pub guild_id: &'a str,
    /// The server whose clans this one uses.
    pub data_id: String,
    pub season: i32,
}

pub fn amount(points: impl Into<i64>) -> String {
    grouped_number(points.into(), FRENCH)
}

impl Page<'_> {
    /// `name`: the end of the name of the text.
    pub fn word(&self, name: &str) -> String {
        said(self.call.lang, &format!("c4_clan_{name}"))
    }

    pub fn worded(&self, name: &str, values: &[(&str, &str)]) -> String {
        said_with(self.call.lang, &format!("c4_clan_{name}"), values)
    }

    pub fn embed(color: u32, title: String, description: String) -> Embed {
        Embed {
            color,
            title,
            description: Some(description),
            timestamp: iso_date(&now()),
            ..Embed::default()
        }
    }

    /// How many members have each role; none known when Discord is silent.
    async fn sizes(&self) -> HashMap<String, i64> {
        let sizes = role_sizes::of_server(&self.call.engine, self.guild_id).await;
        sizes.unwrap_or_else(|error| {
            let guild_id = self.guild_id;
            tracing::warn!(%error, guild_id, "effectifs des clans illisibles");
            HashMap::new()
        })
    }

    /// The name of a member, on the server or not any more.
    pub async fn name_of(&self, user_id: &str) -> String {
        let member = server::member(self.guild_id, user_id).await.ok();
        let member = member.as_deref().and_then(Option::as_ref);
        member.map_or_else(
            || self.worded("unknown_user", &[("id", user_id)]),
            |member| member.shown_name().to_owned(),
        )
    }

    pub async fn list(&self) -> Result<Message, Failed> {
        let clans = clans_of(&self.call.engine.db, &self.data_id).await?;
        if clans.is_empty() {
            return Ok(Message::text(self.word("list_empty")));
        }
        let (sizes, server) = tokio::join!(self.sizes(), self.call.server_name());
        let fields = clans.iter().map(|clan| {
            let count = sizes.get(&clan.role_id).copied().unwrap_or(0).to_string();
            let named = [("name", clan.name.as_str()), ("count", &count)];
            let name = self.worded("list_field_name", &named);
            (name, self.description_of(clan), false)
        });
        let title = [("guild", server.as_deref().unwrap_or_default())];
        let title = self.worded("list_title", &title);
        Ok(Message::embed(Embed {
            fields: fields.collect(),
            ..Self::embed(PRIMARY, title, self.word("list_desc_hint"))
        }))
    }

    fn description_of(&self, clan: &clan::Model) -> String {
        let written = clan.description.clone().filter(|text| !text.is_empty());
        written.unwrap_or_else(|| self.word("no_description"))
    }

    pub async fn leaderboard(&self) -> Result<Message, Failed> {
        let db = &self.call.engine.db;
        let (clans, points) = tokio::try_join!(
            clans_of(db, &self.data_id),
            points_of_clans(db, &self.data_id, self.season),
        )?;
        if clans.is_empty() {
            return Ok(Message::text(self.word("list_empty")));
        }
        let points_of = |clan: &clan::Model| points.get(&clan.id).copied().unwrap_or(0);
        let mut ranked: Vec<&clan::Model> = clans.iter().collect();
        ranked.sort_by_key(|clan| Reverse(points_of(clan)));

        let (sizes, emojis) = tokio::join!(self.sizes(), Emojis::of_discord());
        let mut lines = String::new();
        for (rank, clan) in (1..).zip(ranked) {
            let xp = amount(points_of(clan));
            let count = sizes.get(&clan.role_id).copied().unwrap_or(0).to_string();
            let line = self.worded("leaderboard_line", &[("xp", &xp), ("count", &count)]);
            let place = place(&emojis, rank);
            lines.push_str(&format!("\n{place} **{}**\n{line}\n", clan.name));
        }
        let season = self.season.to_string();
        let title = self.worded("leaderboard_title", &[("season", &season)]);
        Ok(Message::embed(Self::embed(WARNING, title, lines)))
    }

    pub async fn info(&self) -> Result<Message, Failed> {
        const SHOWN: u64 = 10;

        let db = &self.call.engine.db;
        let asked = self.call.text("nom").unwrap_or_default();
        let data_id = self.data_id.as_str();
        let clan = search!(clan::Entity => GuildId eq data_id, Name iexact asked)
            .first(db)
            .await?;
        let Some(clan) = clan else {
            let why = self.worded("info_not_found", &[("name", asked)]);
            return Ok(Message::text(why));
        };
        // Points given to the whole clan count, but nobody brought them.
        let first = search!(contribution::Entity =>
            GuildId eq data_id, ClanId eq &clan.id, Season eq self.season,
            UserId ne WHOLE_CLAN, Xp gt 0, desc Xp)
        .limit(SHOWN);
        let (points, first) =
            tokio::try_join!(points_of_clans(db, data_id, self.season), first.all(db))?;
        let (sizes, emojis, server) = tokio::join!(
            self.sizes(),
            Emojis::of_discord(),
            server::server(self.guild_id)
        );
        let server = server?;
        let role = (*server)
            .as_ref()
            .and_then(|server| server.role(&clan.role_id));

        let mut contributors = String::new();
        for (rank, line) in (1..).zip(&first) {
            let (place, name) = (place(&emojis, rank), self.name_of(&line.user_id).await);
            let xp = amount(line.xp);
            contributors.push_str(&format!("{place} **{name}** : `{xp} XP`\n"));
        }
        if contributors.is_empty() {
            contributors = self.word("info_no_contributions");
        }
        let named = role.map_or_else(
            || format!("ID: {}", clan.role_id),
            |role| format!("@{}", role.name),
        );
        let count = sizes.get(&clan.role_id).copied().unwrap_or(0);
        let total = amount(points.get(&clan.id).copied().unwrap_or(0));
        let fields = vec![
            (self.word("info_field_role"), named, true),
            (self.word("info_field_members"), format!("`{count}`"), true),
            (self.word("info_field_xp"), format!("`{total} XP`"), true),
            (self.word("info_top_contributors"), contributors, false),
        ];
        let color = role.map_or(PRIMARY, |role| role.color);
        let title = self.worded("info_title", &[("name", &clan.name)]);
        Ok(Message::embed(Embed {
            fields,
            ..Self::embed(color, title, self.description_of(&clan))
        }))
    }
}
