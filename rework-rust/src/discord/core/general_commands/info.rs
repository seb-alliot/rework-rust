//! `/info`: the server, its channels, its roles and what Kotbo does there
//! (`apps/bot/src/commands/utility/info.ts`).
use std::cmp::Reverse;

use runique::prelude::*;

use base_discord::{
    requests::messages::{Embed, Message},
    server_content::{
        expressions::{self, Emoji},
        server::{self, Member, Server, kind},
    },
};
use base_discord_people::identities::{banner_of, icon_of};
use base_writing::{format::created_at_of_id, sent_values::date_in};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::{embeds, lists::joined_within, panels::PRIMARY},
    sending::calls::CommandCall,
};
use guild_core::{
    features,
    modules::{MODULES, states::States},
};

/// What Discord takes in a field of an embed.
const LONGEST_FIELD: usize = 1024;
const ICON_SIZE: u16 = 256;
const BANNER_SIZE: u16 = 1024;

pub async fn show(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return refuse(call).await;
    };
    // The members of a big server take a while.
    call.answer_later().await?;
    let (server, emojis, stickers, members, joined_at, known) = tokio::join!(
        server::server(guild_id),
        expressions::emojis(guild_id),
        expressions::stickers(guild_id),
        server::all_members(guild_id),
        kotbo_joined_at(guild_id),
        features::of_server_named(&call.engine.db, guild_id),
    );
    let server = server?;
    let Some(server) = server.as_ref() else {
        return refuse(call).await;
    };
    let sheet = Sheet {
        call,
        server,
        emojis: emojis?,
        sticker_count: stickers?.len(),
        // Without them, only their number is missing.
        bot_count: members.ok().map(|members| bots_among(&members)),
        joined_at,
        running: known?.map(|(_, _, running)| running).unwrap_or_default(),
    };
    call.edit_answer(&Message::embed(sheet.drawn())).await
}

async fn refuse(call: &CommandCall) -> Result<(), Failed> {
    let title = said(call.lang, "c6_info_no_guild_title");
    let details = said(call.lang, "c6_info_no_guild_desc");
    let refusal = Message::embed(embeds::failure(call.lang, &title, details).await);
    if call.has_begun() {
        call.edit_answer(&refusal).await
    } else {
        call.answer_privately(&refusal).await
    }
}

/// Since when the bot is on the server, `None` when Discord doesn't say.
async fn kotbo_joined_at(guild_id: &str) -> Option<NaiveDateTime> {
    let bot_id = server::bot_id().await.ok()?;
    let bot = server::member(guild_id, &bot_id).await.ok()?;
    let bot = bot.as_ref().as_ref()?;
    bot.joined_at.as_deref().and_then(date_in)
}

fn bots_among(members: &[Member]) -> usize {
    members.iter().filter(|member| member.user.bot).count()
}

/// The server and what was found of it.
struct Sheet<'a> {
    call: &'a CommandCall,
    server: &'a Server,
    emojis: Vec<Emoji>,
    sticker_count: usize,
    bot_count: Option<usize>,
    joined_at: Option<NaiveDateTime>,
    running: States,
}

type Field = (String, String, bool);

impl Sheet<'_> {
    fn drawn(&self) -> Embed {
        Embed {
            title: self.server.name.clone(),
            description: Some(self.summary()),
            color: PRIMARY,
            fields: vec![
                (self.said("details_title"), self.details(), true),
                (self.said("stats_title"), self.figures(), true),
                self.roles(),
                self.emojis(),
                self.arrival_of_kotbo(),
                self.modules(),
            ],
            thumbnail: icon_of(self.server, ICON_SIZE),
            image: banner_of(self.server, BANNER_SIZE),
            footer: Some(embeds::asked_by(self.call)),
            ..Embed::default()
        }
    }

    fn said(&self, name: &str) -> String {
        said(self.call.lang, &format!("c6_info_{name}"))
    }

    fn said_with(&self, name: &str, values: &[(&str, &str)]) -> String {
        said_with(self.call.lang, &format!("c6_info_{name}"), values)
    }

    fn counted(&self, name: &str, count: impl ToString) -> String {
        self.said_with(name, &[("count", &count.to_string())])
    }

    fn summary(&self) -> String {
        let server = self.server;
        let online = server.presence_count;
        let people = [
            server
                .member_count
                .map(|count| self.counted("members", count)),
            online.map(|count| self.counted("online", count)),
            self.bot_count.map(|count| self.counted("bots", count)),
        ];
        let people = Vec::from_iter(people.into_iter().flatten()).join(" · ");
        let created = created_at_of_id(server.id()).map(|date| {
            let (day, ago) = (written(&date, 'D'), written(&date, 'R'));
            self.said_with("created", &[("date", &day), ("ago", &ago)])
        });
        let description = server.description.clone();
        let lines = [description, Some(people), created].into_iter().flatten();
        Vec::from_iter(lines.filter(|line| !line.is_empty())).join("\n")
    }

    fn details(&self) -> String {
        let server = self.server;
        let boosts = server.boost_count.unwrap_or(0).to_string();
        let values = [
            ("owner", &*format!("<@{}>", server.owner_id())),
            ("ownerId", server.owner_id()),
            ("tier", &server.premium_tier.to_string()),
            ("boosts", &boosts),
            ("id", server.id()),
        ];
        self.said_with("details_body", &values)
    }

    fn figures(&self) -> String {
        let count = |is_counted: fn(u8) -> bool| {
            let channels = self.server.channels.iter();
            let counted = channels.filter(|channel| is_counted(channel.kind));
            counted.count().to_string()
        };
        let text = count(|kind| {
            matches!(
                kind,
                kind::TEXT | kind::ANNOUNCEMENT | kind::FORUM | kind::MEDIA
            )
        });
        let voice = count(|kind| matches!(kind, kind::VOICE | kind::STAGE));
        let categories = count(|kind| kind == kind::CATEGORY);
        let channels = [
            ("text", text.as_str()),
            ("voice", voice.as_str()),
            ("categories", categories.as_str()),
        ];
        let emojis = [
            ("emojis", &*self.emojis.len().to_string()),
            ("stickers", &self.sticker_count.to_string()),
        ];
        let mut lines = vec![
            self.counted("stat_roles", self.own_roles().count()),
            self.said_with("stat_channels", &channels),
            self.counted("stat_threads", count(kind::is_thread)),
            self.said_with("stat_emojis", &emojis),
        ];
        if let Some(rules) = &self.server.protection.rules_channel_id {
            lines.push(self.said_with("stat_rules", &[("channel", &format!("<#{rules}>"))]));
        }
        lines.join("\n")
    }

    /// The roles, without the one everybody has.
    fn own_roles(&self) -> impl Iterator<Item = &server::Role> {
        let roles = self.server.roles.iter();
        roles.filter(|role| !self.server.is_everyone(role))
    }

    fn roles(&self) -> Field {
        let mut roles = Vec::from_iter(self.own_roles());
        roles.sort_by_key(|role| Reverse(role.position));
        let mentions = roles.iter().map(|role| format!("<@&{}>", role.id));
        self.list(
            "roles_title",
            &Vec::from_iter(mentions),
            ", ",
            "none",
            false,
        )
    }

    fn emojis(&self) -> Field {
        let emojis = self.emojis.iter().map(|emoji| {
            let mark = if emoji.animated { "a" } else { "" };
            format!("<{mark}:{}:{}>", emoji.name, emoji.id)
        });
        self.list("emojis_title", &Vec::from_iter(emojis), " ", "none", false)
    }

    fn arrival_of_kotbo(&self) -> Field {
        let day = self.joined_at.map(|date| written(&date, 'D'));
        let day = day.unwrap_or_else(|| self.said("unknown"));
        (self.said("kotbo_since"), day, true)
    }

    fn modules(&self) -> Field {
        let active = MODULES
            .iter()
            .filter(|module| !module.core && self.running.get(module.key.as_str()) == Some(&true));
        let names = Vec::from_iter(active.map(|module| module.name.as_str()));
        self.list("field_modules_title", &names, " • ", "no_modules", true)
    }

    /// The field of `items`, or the text `none` when there are none.
    fn list(
        &self,
        title: &str,
        items: &[impl AsRef<str>],
        separator: &str,
        none: &str,
        is_beside: bool,
    ) -> Field {
        let value = if items.is_empty() {
            self.said(none)
        } else {
            let more = |count: usize| self.counted("and_more", count);
            joined_within(items, separator, LONGEST_FIELD, more)
        };
        (self.counted(title, items.len()), value, is_beside)
    }
}

/// `date` as Discord writes it for each reader, in the given `style`.
fn written(date: &NaiveDateTime, style: char) -> String {
    format!("<t:{}:{style}>", date.and_utc().timestamp())
}
