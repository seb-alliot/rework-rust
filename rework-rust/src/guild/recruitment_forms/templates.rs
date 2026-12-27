//! The forms offered to start from, as the bot writes them.
use runique::prelude::{
    LazyLock,
    serde_json::{self, Value},
};

static USUAL: LazyLock<Value> = LazyLock::new(|| read(include_str!("usual_form.json")));
static SHORT: LazyLock<Value> = LazyLock::new(|| read(include_str!("short_form.json")));

fn read(form: &str) -> Value {
    serde_json::from_str(form).expect("the form shipped with the server is JSON")
}

/// The whole application: identity, availability, experience, motivation.
pub fn usual_form() -> &'static Value {
    &USUAL
}

/// Four questions.
pub fn short() -> &'static Value {
    &SHORT
}
