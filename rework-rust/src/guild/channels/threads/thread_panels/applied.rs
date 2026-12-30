//! A panel as the bot applies it (`loadThreadPanel`). A row saved before a rule changed may
//! not pass it any more: it is then off, without a button, rather than half applied.
use runique::prelude::{serde_json, *};

use super::{USUAL_COLOUR, sent_panel::panel_in};
use base_database::whole_row::whole_row;
use entities_channels::thread_panel::{Entity, Model};

pub struct AppliedPanel {
    pub id: String,
    /// Where its message is.
    pub channel_id: String,
    pub name: String,
    pub is_on: bool,
    pub colour: u32,
    pub log_channel_id: Option<String>,
    pub buttons: Vec<PanelButton>,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    Public,
    Private,
    Forum,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PanelButton {
    pub id: String,
    pub label: String,
    pub target: Target,
    /// `None` for the channel of the panel.
    pub target_channel_id: Option<String>,
    pub title_label: String,
    pub title_placeholder: String,
    #[serde(rename = "fields")]
    pub questions: Vec<Question>,
    pub name_template: String,
    /// Empty for the usual one.
    pub starter_message: String,
    pub archive_minutes: u32,
    pub slowmode_seconds: u32,
    /// 0 for no limit.
    pub max_open_per_member: usize,
    pub cooldown_seconds: i64,
    /// Empty when everybody may use it.
    pub allowed_role_ids: Vec<String>,
    pub mention_role_ids: Vec<String>,
    /// Put on each post.
    pub forum_tag_ids: Vec<String>,
    /// Those the member picks from.
    pub forum_choice_tag_ids: Vec<String>,
    pub resolved_tag_id: Option<String>,
    pub join_requests: bool,
    /// 0 when only a thread whose owner left can be claimed.
    pub claim_after_days: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    pub id: String,
    pub label: String,
    pub placeholder: String,
    pub style: AnswerStyle,
    pub required: bool,
    pub max_length: u16,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AnswerStyle {
    Short,
    Paragraph,
}

impl AppliedPanel {
    /// The panel `id` of the server. Each server of a network keeps its own.
    pub async fn find(db: &ADb, guild_id: &str, id: &str) -> Result<Option<Self>, DbErr> {
        let saved = search!(Entity => Id eq id, GuildId eq guild_id)
            .first(db)
            .await?;
        Ok(saved.map(Self::of))
    }

    fn of(saved: Model) -> Self {
        let checked = panel_in(&whole_row(&saved)).ok();
        let checked = checked.and_then(|panel| {
            let buttons = serde_json::from_value(panel.buttons.clone());
            let buttons = buttons.inspect_err(
                |error| tracing::error!(%error, panel = saved.id, "boutons du panneau illisibles"),
            );
            Some((panel, buttons.ok()?))
        });
        let Some((panel, buttons)) = checked else {
            return Self {
                id: saved.id,
                channel_id: saved.channel_id,
                name: saved.name,
                is_on: false,
                colour: USUAL_COLOUR,
                log_channel_id: None,
                buttons: Vec::new(),
            };
        };
        let colour = u32::from_str_radix(panel.colour.trim_start_matches('#'), 16);
        Self {
            id: saved.id,
            channel_id: saved.channel_id,
            name: panel.name,
            is_on: panel.enabled,
            colour: colour.unwrap_or(USUAL_COLOUR),
            log_channel_id: panel.log_channel_id,
            buttons,
        }
    }

    pub fn button(&self, id: &str) -> Option<&PanelButton> {
        self.buttons.iter().find(|button| button.id == id)
    }

    /// Where `button` opens its threads.
    pub fn parent_of<'a>(&'a self, button: &'a PanelButton) -> &'a str {
        let own = button.target_channel_id.as_deref();
        own.unwrap_or(&self.channel_id)
    }
}
