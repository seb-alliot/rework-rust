//! What the views of Contenu read in the answer of the bot: the counts, how far
//! they moved, and the bans of the emojis and stickers.

use runique::prelude::serde_json;

use super::bot_answers::{Answer, BanList, BanRule};
use guild_automod::formulaires::Picked;
use server_analytics_frame::{
    drawing::parts::{Ban, share_of},
    overview::Ask,
};
use tools::{
    figures::measures::{Change, Figure},
    writing::translated_texts::{percent, text},
};

pub(super) struct Reading<'a> {
    pub(super) ask: &'a Ask<'a>,
    pub(super) answer: &'a Answer,
    /// `None` when the view shows no ban, or when it couldn't be read.
    pub(super) bans: Option<&'a BanList>,
    pub(super) messages: f64,
}

impl Reading<'_> {
    pub(super) fn count(&self, key: &str) -> f64 {
        self.answer.totals.get(key).copied().unwrap_or_default()
    }

    /// How far a share of the messages moved, in points.
    fn moved(&self, key: &str) -> Option<Change> {
        let earlier = |key: &str| self.answer.previous.get(key).copied().unwrap_or_default();
        let before = earlier("messages");
        if !self.ask.settings.compare || before <= 0.0 {
            return None;
        }
        Some(Change::points(
            share_of(self.count(key), self.messages) - share_of(earlier(key), before),
        ))
    }

    /// A share of the messages, and how far it moved.
    pub(super) fn share_figure(&self, label: &str, key: &str, digits: usize) -> Figure {
        let share = share_of(self.count(key), self.messages);
        Figure::new(label, percent(share, digits)).changed(self.moved(key))
    }

    fn banned(&self, kind: &str, key: &str) -> Option<&BanRule> {
        self.bans?
            .rules
            .iter()
            .find(|rule| rule.kind == kind && rule.key == key)
    }

    /// What bans an emoji or a sticker, or lifts its ban.
    pub(super) fn ban_of(
        &self,
        kind: &'static str,
        key: &str,
        name: Option<&str>,
        icon: Option<&str>,
    ) -> Option<Ban> {
        self.bans?;
        Some(match self.banned(kind, key) {
            Some(rule) => Ban {
                label: text("eb_unban"),
                picked: None,
                removes: Some(format!(
                    "{}/emoji-bans/{}/delete",
                    self.ask.here,
                    runique::urlencoding::encode(&rule.id)
                )),
            },
            None => Ban {
                label: text("eb_ban"),
                picked: Some(
                    serde_json::to_string(&Picked {
                        kind: kind.to_string(),
                        key: key.to_string(),
                        name: name.map(str::to_string),
                        icon_url: icon.map(str::to_string),
                    })
                    .unwrap_or_default(),
                ),
                removes: None,
            },
        })
    }
}
