//! The items a game holds until the player goes out, as the bot writes them on its row:
//! `[{ itemName, emoji }]`.
use runique::prelude::serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loot {
    pub item_name: String,
    pub emoji: Option<String>,
}

/// Several of the same item.
#[derive(Clone, Debug)]
pub struct Stack {
    pub loot: Loot,
    pub quantity: i32,
}

impl Loot {
    /// What a row holds; an entry without a name is left out.
    pub fn all_in(stored: &Value) -> Vec<Self> {
        let entries = stored.as_array().into_iter().flatten();
        let read = entries.filter_map(|entry| {
            let written = |name: &str| {
                let text = entry.get(name).and_then(Value::as_str);
                text.filter(|text| !text.is_empty())
                    .map(ToString::to_string)
            };
            Some(Self {
                item_name: written("itemName")?,
                emoji: written("emoji"),
            })
        });
        read.collect()
    }

    pub(super) fn as_stored(&self) -> Value {
        json!({ "itemName": self.item_name, "emoji": self.emoji })
    }
}

impl Stack {
    /// One for each item, in the order they fell.
    pub fn all_of(loot: Vec<Loot>) -> Vec<Self> {
        let mut stacks: Vec<Self> = Vec::new();
        for one in loot {
            let known = stacks
                .iter_mut()
                .find(|stack| stack.loot.item_name == one.item_name);
            match known {
                Some(stack) => stack.quantity += 1,
                None => stacks.push(Self {
                    loot: one,
                    quantity: 1,
                }),
            }
        }
        stacks
    }
}
