//! What a screen shows, before it is a message.
use runique::prelude::{
    serde_json::{self, Value},
    tracing,
};

use crate::{icons::colors, texts::GameText};
use base_discord::requests::{
    attached_files::AttachedFile,
    messages::{Embed, Message, components::Component, container_with},
};

/// All that a message may hold, whatever is inside what.
const MOST_COMPONENTS: usize = 40;
const LONGEST_NOTE: usize = 400;
const LONGEST_FOOTER: usize = 2_048;

enum Body {
    Embeds(Vec<Embed>),
    Container { color: u32, parts: Vec<Component> },
}

pub struct View {
    body: Body,
    rows: Vec<Component>,
    pictures: Vec<AttachedFile>,
}

impl View {
    /// Embeds one under the other, each in its own container.
    pub fn of_embeds(embeds: Vec<Embed>) -> Self {
        Self::of(Body::Embeds(embeds))
    }

    /// The parts of a container, for what an embed can't hold.
    pub fn of_parts(color: u32, parts: Vec<Component>) -> Self {
        Self::of(Body::Container { color, parts })
    }

    fn of(body: Body) -> Self {
        Self {
            body,
            rows: Vec::new(),
            pictures: Vec::new(),
        }
    }

    /// Rows of buttons and menus, under those already there.
    pub fn with_rows(mut self, rows: impl IntoIterator<Item = Component>) -> Self {
        self.rows.extend(rows);
        self
    }

    /// A picture the view shows as `attachment://name`; nothing without one.
    pub fn with_picture(mut self, picture: Option<AttachedFile>) -> Self {
        self.pictures.extend(picture);
        self
    }

    /// What an action just did, in small at the bottom of the screen.
    pub fn with_note(mut self, note: &str) -> Self {
        if note.is_empty() {
            return self;
        }
        match &mut self.body {
            Body::Container { parts, .. } => {
                let note = note.shortened(LONGEST_NOTE);
                parts.push(Component::text(format!("-# {note}")));
            }
            Body::Embeds(embeds) => {
                if let Some(first) = embeds.first_mut() {
                    first.footer = Some(note.shortened(LONGEST_FOOTER));
                }
            }
        }
        self
    }

    /// The buttons are inside the container, for the screen to change as a whole.
    pub async fn into_message(self) -> Message {
        let mut rows = self.rows;
        if !rows.is_empty() {
            rows.insert(0, Component::separator(true));
        }
        let containers = match self.body {
            Body::Container { color, mut parts } => {
                parts.append(&mut rows);
                vec![Component::container(Some(color), parts)]
            }
            Body::Embeds(embeds) if embeds.is_empty() => {
                vec![Component::container(Some(colors::HUB), rows)]
            }
            Body::Embeds(embeds) => {
                let last = embeds.len() - 1;
                let mut containers = Vec::with_capacity(embeds.len());
                for (at, embed) in embeds.iter().enumerate() {
                    let under = if at == last {
                        std::mem::take(&mut rows)
                    } else {
                        Vec::new()
                    };
                    containers.push(container_with(embed, under).await);
                }
                containers
            }
        };
        let count = serde_json::to_value(&containers).map_or(0, |all| components_in(&all));
        if count > MOST_COMPONENTS {
            tracing::error!(
                "Écran à {count} composants, au-delà des {MOST_COMPONENTS} autorisés : Discord le refusera."
            );
        }
        Message {
            files: self.pictures,
            // Without this, the picture of a screen would stay under the next one.
            kept_files: Some(Vec::new()),
            ..Message::components(containers)
        }
    }
}

/// A node without a type only wraps others.
fn components_in(node: &Value) -> usize {
    match node {
        Value::Array(nodes) => nodes.iter().map(components_in).sum(),
        Value::Object(_) => {
            let inside = ["components", "accessory", "items"];
            let inside = inside.iter().filter_map(|name| node.get(name));
            usize::from(node["type"].is_number()) + inside.map(components_in).sum::<usize>()
        }
        _ => 0,
    }
}
