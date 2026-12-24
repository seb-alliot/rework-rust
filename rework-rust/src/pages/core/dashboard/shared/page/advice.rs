//! An advice above a page: `components/feedback/callout.html`.
use runique::prelude::Serialize;

#[derive(Serialize)]
pub struct Advice {
    pub level: &'static str,
    pub title: String,
    pub text: String,
    /// What the button to the settings says, if they can help.
    pub action: Option<String>,
}
