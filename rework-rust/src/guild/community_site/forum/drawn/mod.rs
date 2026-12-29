//! The forum as the pages of a site show it (`siteForumPages.ts`): the script
//! of the site puts these pieces in the page at each change.
//!
//! They are drawn for anyone: the buttons of an author and of the staff are
//! there, hidden, and the script shows them to who may use them.
pub(super) mod index;
pub(super) mod posts;
pub(super) mod topics;

use runique::{prelude::*, translation::Lang, utils::aliases::ADb};

use super::{pages_of, topic};
use crate::{
    site_html::{CHECK, said},
    visitors::Visit,
};
use base_database::data_server::data_server;
use base_writing::html::escaped;
use entities_websites::site_member_settings as settings;

/// What each piece is drawn with.
pub(super) struct Drawing<'a> {
    pub(super) db: &'a ADb,
    pub(super) guild_id: &'a str,
    pub(super) site_id: &'a str,
    pub(super) site_slug: &'a str,
    pub(super) lang: Lang,
}

impl<'a> Drawing<'a> {
    pub(super) fn of(visit: &'a Visit) -> Self {
        Self {
            db: visit.db(),
            guild_id: &visit.site.guild_id,
            site_id: &visit.site.id,
            site_slug: &visit.site.slug,
            lang: visit.lang,
        }
    }

    /// A text of the forum, already escaped.
    fn said(&self, key: &str, values: &[(&str, &str)]) -> String {
        said(self.lang, &format!("site_forum_{key}"), values)
    }

    /// The same, for who escapes it.
    fn text(&self, key: &str) -> String {
        self.lang.get(&format!("bot.site_forum_{key}")).into_owned()
    }

    /// Those of `user_ids` who hid their profile: neither their name nor their
    /// picture shows.
    async fn hidden_among(&self, user_ids: &[&str]) -> Result<HashSet<String>, DbErr> {
        if user_ids.is_empty() {
            return Ok(HashSet::new());
        }
        let data_id = data_server(self.db, self.guild_id).await;
        let hidden: Vec<String> = search!(settings::Entity =>
            GuildId eq data_id, UserId in (user_ids), ProfileHidden eq true)
        .into_select()
        .select_only()
        .column(settings::Column::UserId)
        .into_tuple()
        .all(self.db)
        .await?;
        Ok(hidden.into_iter().collect())
    }

    fn solved_pill(&self) -> String {
        let (icon, said) = (CHECK.drawn(12), self.said("solved", &[]));
        format!("<span class=\"pill pill-ok\">{icon} {said}</span>")
    }

    /// The links to the pages around `page`; nothing for a single one.
    fn pager(&self, base: &str, page: u64, count: u64) -> String {
        let pages = pages_of(count);
        if pages <= 1 {
            return String::new();
        }
        let link = |to: u64, key: &str, rel: &str| {
            let query = if to == 1 {
                String::new()
            } else {
                format!("?page={to}")
            };
            format!(
                "<a class=\"btn btn-secondary btn-sm\" href=\"{}{query}\" rel=\"{rel}\">{}</a>",
                escaped(base),
                self.said(key, &[])
            )
        };
        let nothing = || "<span></span>".to_string();
        let before = if page > 1 {
            link(page - 1, "prev", "prev")
        } else {
            nothing()
        };
        let after = if page < pages {
            link(page + 1, "next", "next")
        } else {
            nothing()
        };
        let place = self.said(
            "page_of",
            &[("page", &page.to_string()), ("pages", &pages.to_string())],
        );
        format!(
            "<nav class=\"forum-pager\" aria-label=\"{}\">{before}<span class=\"forum-pager-pos\">{place}</span>{after}</nav>",
            self.said("pages", &[])
        )
    }

    fn path_of(&self, category_slug: &str, topic: &topic::Model) -> String {
        super::writing::path_of(self.site_slug, category_slug, topic)
    }
}
