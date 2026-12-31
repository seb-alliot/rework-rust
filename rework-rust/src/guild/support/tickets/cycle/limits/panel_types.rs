//! The types of tickets of a server, as opening one reads them: the settings are
//! free JSON, some written long ago.
// Bot: ticketService.ts, `normalizeTicketPanelTypes`; ticketTypeLook.ts.
use runique::{prelude::serde_json::Value, translation::Lang};

use crate::{
    cycle::said,
    setup::{
        settings::TicketSettings,
        ticket_types::{COLOUR, LONGEST_ADDRESS, LONGEST_FOOTER, is_address},
    },
};
use base_discord::requests::messages::components::Style;
use base_writing::sent_values::{cut_text, text};

/// The emoji of a type that has none.
pub const USUAL_EMOJI: &str = "📩";
/// Over what an automation says of the ticket it opens.
const OPENED_ALONE: &str = "🎫 Ticket ouvert automatiquement";

/// Where a ticket lives.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Channel,
    Thread,
    /// Through private messages, the staff answering in a thread.
    Private,
}

impl Mode {
    fn named(name: &str) -> Option<Self> {
        match name {
            "CHANNEL" => Some(Self::Channel),
            "THREAD" => Some(Self::Thread),
            "DM" => Some(Self::Private),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Channel => "CHANNEL",
            Self::Thread => "THREAD",
            Self::Private => "DM",
        }
    }
}

/// The channel another module opens for a ticket of its own.
pub struct Room {
    pub label: String,
    /// The category, else the one of the tickets.
    pub category_id: Option<String>,
    /// Opened on the server of the staff, when there is one.
    pub is_on_staff_server: bool,
    pub staff_server_category_id: Option<String>,
}

/// What isn't said follows the server.
pub struct PanelType {
    pub id: String,
    pub label: String,
    pub description: Option<String>,
    pub emoji: Option<String>,
    pub category_id: Option<String>,
    pub button_style: Style,
    pub welcome_title: Option<String>,
    pub welcome_desc: Option<String>,
    pub embed_color: Option<String>,
    pub embed_thumbnail: Option<String>,
    pub embed_image: Option<String>,
    pub embed_footer: Option<String>,
    pub panel_channel_id: Option<String>,
    pub panel_title: Option<String>,
    pub panel_desc: Option<String>,
    mode: Option<Mode>,
    pub is_anonymous: bool,
    pub is_relayed_to_staff_server: bool,
    pub is_on_staff_server: bool,
    pub staff_server_category_id: Option<String>,
    /// The name of its channel, the one of who opens it when it isn't said.
    pub channel_name: Option<String>,
    lock_until_claim: Option<bool>,
    require_approval: Option<bool>,
    pub most_open: Option<i32>,
    pub minutes_between: Option<i32>,
    pub most_in_period: Option<i32>,
    pub most_reopened: Option<i32>,
}

impl PanelType {
    /// The types of the server; one made of its settings when it has none.
    pub fn all(settings: &TicketSettings, lang: &Lang) -> Vec<Self> {
        let or_said = |written: &str, key: &str| {
            if written.is_empty() {
                said(lang, key)
            } else {
                written.to_string()
            }
        };
        let label = or_said(&settings.ticket_embed_button_text, "y3_ticket_open_ticket");
        let description = or_said(&settings.ticket_embed_desc, "y3_ticket_default_type_desc");
        Self::all_or(settings, label, description)
    }

    /// [`Self::all`], the only type of a server without any being named `label`.
    pub fn all_or(settings: &TicketSettings, label: String, description: String) -> Vec<Self> {
        let types = settings.ticket_types.as_ref().and_then(Value::as_array);
        match types {
            Some(types) if !types.is_empty() => {
                let types = types.iter().filter(|item| item.is_object());
                (1..)
                    .zip(types)
                    .map(|(rank, item)| Self::read(item, rank))
                    .collect()
            }
            _ => {
                let mut only = Self::read(&Value::Null, 1);
                only.id = "legacy".to_string();
                only.label = label;
                only.description = Some(description);
                only.emoji = Some(USUAL_EMOJI.to_string());
                only.category_id = settings.ticket_category_id.clone();
                vec![only]
            }
        }
    }

    /// A channel another module opens, with none of the settings of the types.
    pub(crate) fn of_module(id: &str, room: Room) -> Self {
        let mut only = Self::read(&Value::Null, 1);
        only.id = id.to_string();
        only.label = room.label;
        only.category_id = room.category_id;
        only.mode = Some(Mode::Channel);
        only.is_on_staff_server = room.is_on_staff_server;
        only.staff_server_category_id = room.staff_server_category_id;
        only.lock_until_claim = Some(false);
        only.require_approval = Some(false);
        only
    }

    /// The type an automation opens a ticket of, always in the channel `channel_name` of the
    /// server, where the member writes at once. `wanted` is its identifier or its name; without
    /// any, the ticket has no type and follows the server. `None` for one that doesn't exist.
    // Bot: ticketTypeRef.ts, `findTicketType`.
    pub(in crate::cycle) fn of_automation(
        settings: &TicketSettings,
        wanted: &str,
        channel_name: String,
        lang: &Lang,
    ) -> Option<Self> {
        let mut kind = match wanted.trim() {
            "" => {
                let room = Room {
                    label: String::new(),
                    category_id: None,
                    is_on_staff_server: false,
                    staff_server_category_id: None,
                };
                Self::of_module("", room)
            }
            wanted => {
                let mut types = Self::all(settings, lang);
                let name = wanted.to_lowercase();
                let place = types.iter().position(|kind| kind.id == wanted);
                let named = |kind: &Self| kind.label.trim().to_lowercase() == name;
                let place = place.or_else(|| types.iter().position(named))?;
                let known = types.swap_remove(place);
                Self {
                    mode: Some(Mode::Channel),
                    is_on_staff_server: false,
                    lock_until_claim: Some(false),
                    ..known
                }
            }
        };
        kind.channel_name = Some(channel_name);
        kind.welcome_title = Some(OPENED_ALONE.to_string());
        kind.welcome_desc = Some("{user} {staff_mention}\n\n{reason}".to_string());
        Some(kind)
    }

    /// The same type in the mode `name`, whatever it says today.
    pub(crate) fn in_mode(mut self, name: &str) -> Self {
        self.mode = Some(Mode::named(name).unwrap_or(Mode::Channel));
        self
    }

    /// The type `type_id`, the first one when it is no longer there.
    pub fn chosen(settings: &TicketSettings, type_id: Option<&str>, lang: &Lang) -> Option<Self> {
        let mut types = Self::all(settings, lang);
        let place = types
            .iter()
            .position(|kind| type_id == Some(kind.id.as_str()))
            .unwrap_or(0);
        (place < types.len()).then(|| types.swap_remove(place))
    }

    pub fn mode(&self, settings: &TicketSettings) -> Mode {
        let of_server = || Mode::named(&settings.ticket_mode).unwrap_or(Mode::Channel);
        self.mode.unwrap_or_else(of_server)
    }

    /// Whether nobody writes in the ticket before the staff takes it. One in
    /// private messages has no channel to lock.
    pub fn is_locked_until_claim(&self, settings: &TicketSettings) -> bool {
        self.mode(settings) != Mode::Private
            && self
                .lock_until_claim
                .unwrap_or(settings.ticket_lock_until_claim)
    }

    /// Whether the staff accepts the request before the ticket opens.
    pub fn is_reviewed(&self, settings: &TicketSettings) -> bool {
        self.require_approval
            .unwrap_or(settings.ticket_approval_enabled)
    }

    fn read(item: &Value, rank: usize) -> Self {
        let kept = |name: &str| {
            let kept = text(item.get(name));
            (!kept.is_empty()).then(|| kept.to_string())
        };
        let cut = |name: &str, longest: usize| {
            let written = item.get(name).and_then(Value::as_str)?;
            Some(cut_text(written.trim(), longest).to_string())
        };
        let picture =
            |name: &str| kept(name).filter(|url| url.len() <= LONGEST_ADDRESS && is_address(url));
        let is = |name: &str| item.get(name) == Some(&Value::Bool(true));
        let flag = |name: &str| item.get(name).and_then(Value::as_bool);
        let number = |name: &str| {
            let number = item.get(name).and_then(Value::as_f64)?.floor();
            (number >= 1.0).then_some(number as i32)
        };
        Self {
            id: kept("id").unwrap_or_else(|| format!("ticket-type-{rank}")),
            label: cut("label", 80)
                .filter(|label| !label.is_empty())
                .unwrap_or_else(|| format!("Ticket {rank}")),
            description: cut("description", 200),
            emoji: cut("emoji", 64),
            category_id: kept("categoryId"),
            button_style: match item.get("buttonStyle").and_then(Value::as_str) {
                Some("SECONDARY") => Style::Secondary,
                Some("SUCCESS") => Style::Success,
                Some("DANGER") => Style::Danger,
                _ => Style::Primary,
            },
            welcome_title: kept("welcomeTitle"),
            welcome_desc: kept("welcomeDesc"),
            embed_color: kept("embedColor").filter(|colour| COLOUR.is_match(colour)),
            embed_thumbnail: picture("embedThumbnail"),
            embed_image: picture("embedImage"),
            embed_footer: cut("embedFooter", LONGEST_FOOTER).filter(|foot| !foot.is_empty()),
            panel_channel_id: kept("panelChannelId"),
            panel_title: kept("panelTitle"),
            panel_desc: kept("panelDesc"),
            mode: item
                .get("mode")
                .and_then(Value::as_str)
                .and_then(Mode::named),
            is_anonymous: is("anonymous"),
            is_relayed_to_staff_server: is("staffServerRelay"),
            is_on_staff_server: is("staffServerChannel"),
            staff_server_category_id: kept("staffServerCategoryId"),
            channel_name: None,
            lock_until_claim: flag("lockUntilClaim"),
            require_approval: flag("requireApproval"),
            most_open: number("quotaOpenMax"),
            minutes_between: number("quotaCooldownMinutes"),
            most_in_period: number("quotaPeriodMax"),
            most_reopened: number("quotaReopenMax"),
        }
    }
}

/// A colour as the settings write it, the bot's own when it isn't one.
pub fn colour(written: &str) -> u32 {
    u32::from_str_radix(written.trim_start_matches('#'), 16)
        .unwrap_or(crate::records::journal::PRIMARY)
}
