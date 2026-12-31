//! The buttons under a message an automation sends: one by line, `Label | key | answer`.
// Bot: workflow/buttons.ts.
use runique::prelude::serde_json::Value;

use base_discord::requests::messages::components::{self, Component, Style};
use base_writing::sent_values::{cut_text, length};
use guild_workflows::graph::filters::button_key;

const PREFIX: &str = "wfbtn";

/// The most Discord puts in a row: one is enough here.
const MOST_BUTTONS: usize = 5;
const LONGEST_LABEL: usize = 80;
const LONGEST_REPLY: usize = 2000;
const LONGEST_CUSTOM_ID: usize = 100;

/// One of them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button {
    pub label: String,
    /// What the trigger of a click listens to.
    pub key: String,
    /// Shown to who pressed it alone, empty when there is nothing to say.
    pub reply: String,
}

/// What the identifier of a button on Discord says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pressed<'a> {
    pub workflow_id: &'a str,
    /// The node that sent the message.
    pub node_id: &'a str,
    pub key: &'a str,
}

/// Those `written` in a node. A line without a label, or whose key is impossible or already
/// taken, is left out: the buttons never keep a message from being sent.
pub fn parse(written: &str) -> Vec<Button> {
    let mut buttons: Vec<Button> = Vec::new();
    for line in written.split('\n') {
        let mut parts = line.splitn(3, '|').map(str::trim);
        let label = cut_text(parts.next().unwrap_or_default(), LONGEST_LABEL);
        if label.is_empty() {
            continue;
        }
        // Without a key, the label gives it.
        let key = parts.next().filter(|key| !key.is_empty());
        let key = button_key(key.unwrap_or(label));
        if key.is_empty() || buttons.iter().any(|button| button.key == key) {
            continue;
        }
        buttons.push(Button {
            label: label.to_string(),
            key,
            reply: with_lines(parts.next().unwrap_or_default(), LONGEST_REPLY),
        });
        if buttons.len() == MOST_BUTTONS {
            break;
        }
    }
    buttons
}

/// `text`, where a typed `\n` starts a new line.
pub(super) fn with_lines(text: &str, longest: usize) -> String {
    cut_text(&text.replace("\\n", "\n"), longest).to_string()
}

/// `None` when it would be too long for Discord.
pub fn custom_id(workflow_id: &str, node_id: &str, key: &str) -> Option<String> {
    let id = format!("{PREFIX}:{workflow_id}:{node_id}:{key}");
    (length(&id) <= LONGEST_CUSTOM_ID).then_some(id)
}

/// `None` for what isn't one of these buttons. A key never holds a colon, a node may.
pub fn read_custom_id(custom_id: &str) -> Option<Pressed<'_>> {
    let named = custom_id.strip_prefix(PREFIX)?.strip_prefix(':')?;
    let (workflow_id, rest) = named.split_once(':')?;
    let (node_id, key) = rest.rsplit_once(':')?;
    let is_whole = [workflow_id, node_id, key]
        .iter()
        .all(|part| !part.is_empty());
    is_whole.then_some(Pressed {
        workflow_id,
        node_id,
        key,
    })
}

/// The row of those `set` in the node. None for a graph never saved: a click would have
/// nothing to read again.
pub(super) fn row(workflow_id: &str, node_id: &str, set: &Value) -> Option<Component> {
    if workflow_id.is_empty() || node_id.is_empty() {
        return None;
    }
    let buttons = parse(set.as_str()?).into_iter().filter_map(|button| {
        let id = custom_id(workflow_id, node_id, &button.key)?;
        Some(components::Button::new(Style::Primary, id, button.label))
    });
    let buttons: Vec<_> = buttons.collect();
    (!buttons.is_empty()).then(|| Component::buttons(buttons))
}
