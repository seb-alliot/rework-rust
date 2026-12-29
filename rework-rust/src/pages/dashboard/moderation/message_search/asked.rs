//! What the address asks of the page.
use runique::prelude::*;

use super::search_form::PAGE_SIZE;
use base_writing::format::is_discord_id;
use guild_message_logs::Search;
use runique::urlencoding::encode;

/// Under the names the API gives them.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Asked {
    pub(super) q: String,
    pub(super) channel_id: String,
    pub(super) author_id: String,
    pub(super) is_bot: String,
    pub(super) order: String,
    pub(super) has_attachment: Option<String>,
    pub(super) include_deleted: Option<String>,
    pub(super) offset: Option<u32>,
}

impl Asked {
    pub(super) fn search(&self, offset: u32) -> Search {
        let id = |id: &str| {
            let id = Some(id.trim()).filter(|id| is_discord_id(id));
            id.unwrap_or_default().to_string()
        };
        let checked = |box_: &Option<String>| box_.as_ref().map_or("", |_| "true").to_string();
        Search {
            q: self.q.clone(),
            channel_id: id(&self.channel_id),
            author_id: id(&self.author_id),
            is_bot: self.is_bot.clone(),
            has_attachment: checked(&self.has_attachment),
            include_deleted: checked(&self.include_deleted),
            order: self.order.clone(),
            limit: PAGE_SIZE.to_string(),
            offset: offset.to_string(),
            ..Default::default()
        }
    }

    /// The page's own address, after its `?`: the search, and how far it is.
    pub(super) fn here(&self) -> String {
        let offset = self.offset.filter(|offset| *offset > 0);
        let offset = offset.map(|offset| format!("offset={offset}"));
        format!("{}{}", self.query(), offset.unwrap_or_default())
    }

    /// The search in the page's own address: `q=…&`.
    pub(super) fn query(&self) -> String {
        let mut query = String::new();
        let mut add = |name: &str, value: &str| {
            if !value.is_empty() {
                query.push_str(name);
                query.push('=');
                query.push_str(&encode(value));
                query.push('&');
            }
        };
        add("q", self.q.trim());
        for (name, id) in [
            ("channelId", self.channel_id.trim()),
            ("authorId", self.author_id.trim()),
        ] {
            add(name, if is_discord_id(id) { id } else { "" });
        }
        add("isBot", &self.is_bot);
        add("order", &self.order);
        for (name, box_) in [
            ("hasAttachment", &self.has_attachment),
            ("includeDeleted", &self.include_deleted),
        ] {
            add(name, box_.as_ref().map_or("", |_| "true"));
        }
        query
    }

    pub(super) fn filters(&self) -> usize {
        [
            !self.channel_id.is_empty(),
            !self.author_id.trim().is_empty(),
            !self.is_bot.is_empty(),
            !self.order.is_empty(),
            self.has_attachment.is_some(),
            self.include_deleted.is_some(),
        ]
        .into_iter()
        .filter(|used| *used)
        .count()
    }
}
