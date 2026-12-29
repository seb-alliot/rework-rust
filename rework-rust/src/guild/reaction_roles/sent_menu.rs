//! A menu of roles as the dashboard sends it, read and checked.
use runique::{
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    translation::tf,
};

use super::bad_request;
use base_web::response::Failure;
use base_writing::sent_values::{cut_text, is_truthy, text};

/// Discord takes five rows of five buttons: beyond, it refuses the whole message.
pub(super) const MOST_BUTTONS: usize = 25;
const LONGEST_DESCRIPTION: usize = 1000;
const LONGEST_ROLE_NAME: usize = 100;
const HIGHEST_COLOR: u64 = 0xff_ffff;

pub(super) const TOGGLE: &str = "toggle";
pub(super) const ADD_ONLY: &str = "add_only";
pub(super) const EXCLUSIVE: &str = "exclusive";
const MENU_MODES: [&str; 3] = [TOGGLE, ADD_ONLY, EXCLUSIVE];
const BUTTON_MODES: [&str; 2] = [TOGGLE, ADD_ONLY];
const STYLES: [&str; 4] = ["primary", "secondary", "success", "danger"];

/// A role to make when the menu is published, as a preset proposes it.
pub(super) struct NewRole {
    pub name: String,
    pub color: Option<u32>,
}

pub(super) struct SentButton {
    /// What is saved of it: `emoji`, `label`, `mode` and `style`.
    look: Map<String, Value>,
    pub role_id: String,
    /// Only without a role: one picked by hand wins over the proposal.
    pub new_role: Option<NewRole>,
}

impl SentButton {
    pub fn saved(mut self) -> Value {
        self.look.insert("roleId".to_string(), json!(self.role_id));
        Value::Object(self.look)
    }
}

/// The settings of a menu; `None` for what wasn't sent.
pub(super) struct SentMenu {
    pub title: Option<String>,
    pub channel_id: Option<String>,
    pub buttons: Option<Vec<SentButton>>,
    pub mode: Option<&'static str>,
    pub description: Option<Option<String>>,
    pub shows_counts: Option<bool>,
    pub color: Option<Option<String>>,
}

/// Refuses an empty title, channel or list of buttons, and more of these than Discord
/// takes.
pub(super) fn menu_in(sent: &Value) -> Result<SentMenu, Failure> {
    let needed = |name: &str| match sent.get(name) {
        None => Ok(None),
        Some(Value::String(text)) if !text.is_empty() => Ok(Some(text.clone())),
        Some(_) => Err(bad_request("api.role_menu_incomplete")),
    };
    let buttons = match sent.get("options") {
        None => None,
        Some(Value::Array(buttons)) if !buttons.is_empty() => {
            if buttons.len() > MOST_BUTTONS {
                let why = tf("api.role_menu_too_many_buttons", &[&MOST_BUTTONS]);
                return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
            }
            let read = buttons.iter().map(button).collect::<Option<Vec<_>>>();
            Some(read.ok_or_else(|| bad_request("api.payload_invalid"))?)
        }
        Some(_) => return Err(bad_request("api.role_menu_incomplete")),
    };
    Ok(SentMenu {
        title: needed("title")?,
        channel_id: needed("channelId")?,
        buttons,
        mode: sent.get("buttonMode").map(|mode| menu_mode(mode.as_str())),
        description: sent.get("description").map(|sent| {
            let kept = cut_text(text(Some(sent)), LONGEST_DESCRIPTION);
            (!kept.is_empty()).then(|| kept.to_string())
        }),
        shows_counts: sent.get("showCounts").and_then(Value::as_bool),
        color: sent.get("embedColor").map(color),
    })
}

/// A mode that isn't one counts as `toggle`.
pub(super) fn menu_mode(mode: Option<&str>) -> &'static str {
    one_of(&MENU_MODES, mode).unwrap_or(TOGGLE)
}

/// The mode written on a button; none when it follows its menu.
pub(super) fn button_mode(mode: Option<&str>) -> Option<&'static str> {
    one_of(&BUTTON_MODES, mode)
}

fn one_of(known: &[&'static str], sent: Option<&str>) -> Option<&'static str> {
    known.iter().copied().find(|name| sent == Some(*name))
}

/// `#RRGGBB`, `None` for the usual one.
fn color(sent: &Value) -> Option<String> {
    let digits = text(Some(sent));
    let digits = digits.strip_prefix('#').unwrap_or(digits);
    let is_color = digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit());
    is_color.then(|| format!("#{}", digits.to_ascii_uppercase()))
}

/// `None` when it isn't one. A mode or a style Kotbo doesn't know is left out: the
/// button then follows its menu.
fn button(sent: &Value) -> Option<SentButton> {
    let sent = sent.as_object()?;
    let mut look = Map::new();
    look.insert("label".to_string(), json!(sent.get("label")?.as_str()?));
    if let Some(emoji) = sent.get("emoji").filter(|emoji| is_truthy(emoji)) {
        look.insert("emoji".to_string(), json!(emoji.as_str()?));
    }
    let written = |name: &str| sent.get(name).and_then(Value::as_str);
    let settings = [
        ("mode", button_mode(written("mode"))),
        ("style", one_of(&STYLES, written("style"))),
    ];
    for (name, value) in settings {
        if let Some(value) = value {
            look.insert(name.to_string(), json!(value));
        }
    }
    let role_id = written("roleId").unwrap_or_default().to_string();
    let new_role = sent.get("newRole").filter(|_| role_id.is_empty());
    Some(SentButton {
        look,
        new_role: new_role.and_then(new_role_in),
        role_id,
    })
}

/// Without a name, there is nothing to make.
fn new_role_in(sent: &Value) -> Option<NewRole> {
    let name = cut_text(text(sent.get("name")), LONGEST_ROLE_NAME);
    let color = sent["color"].as_u64();
    let color = color.filter(|color| *color <= HIGHEST_COLOR);
    (!name.is_empty()).then(|| NewRole {
        name: name.to_string(),
        color: color.and_then(|color| color.try_into().ok()),
    })
}
