//! What is edited in a dialog of the growth of the site: a vote site, a category of the
//! forum. The bot writes them and holds their limits.
use runique::prelude::{
    serde_json::{Map, Value, json},
    *,
};

use form_shared::settings_parts::{
    ON, field_text, id_sent, ids_sent, numbers_sent, several_ids, toggle,
};

const COOLDOWN: &str = "cooldownHours";
const WRITERS: &str = "writeRoleIds";
const STAFF_ONLY: &str = "staffTopicsOnly";

/// A ranking site where the members vote for the server.
#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct VoteSiteCard {
    pub form: Forms,
}

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ForumCategoryCard {
    pub form: Forms,
}

impl VoteSiteCard {
    pub const NAME: &'static str = "vote_site";

    /// The name and the key left empty aren't sent: the bot keeps those it has. The
    /// ranking site is only picked for a new one.
    pub fn body(&self) -> Value {
        let form = &self.form;
        let mut body: Map<_, _> = ["provider", "label", "verificationKey"]
            .into_iter()
            .map(|name| (name, field_text(form, name)))
            .filter(|(_, value)| !value.is_empty())
            .map(|(name, value)| (name.to_string(), json!(value)))
            .collect();
        body.insert("voteUrl".to_string(), json!(field_text(form, "voteUrl")));
        let cooldown = numbers_sent(form, &[COOLDOWN]).remove(COOLDOWN);
        body.insert(COOLDOWN.to_string(), cooldown.unwrap_or(Value::Null));
        Value::Object(body)
    }
}

impl ForumCategoryCard {
    pub const NAME: &'static str = "forum_category";

    /// Whether it follows a channel of Discord.
    pub fn is_mirror(&self) -> bool {
        field_text(&self.form, "mode") == "MIRROR"
    }

    pub fn body(&self) -> Value {
        let form = &self.form;
        let channel = if self.is_mirror() {
            id_sent(form, "channelId")
        } else {
            Value::Null
        };
        json!({
            "name": field_text(form, "name"),
            "description": field_text(form, "description"),
            "mode": field_text(form, "mode"),
            "channelId": channel,
            WRITERS: ids_sent(form, WRITERS),
            STAFF_ONLY: field_text(form, STAFF_ONLY) == ON,
        })
    }
}

impl FormAccess for VoteSiteCard {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in ["provider", "label", "verificationKey", "voteUrl", COOLDOWN] {
            form.field(&TextField::plaintext(name));
        }
    }
}

impl FormAccess for ForumCategoryCard {
    impl_form_access!();

    // Drawn by the page: its lists keep what is saved, even gone from Discord.
    fn register_fields(form: &mut Forms) {
        for name in ["name", "description", "mode", "channelId"] {
            form.field(&TextField::plaintext(name));
        }
        toggle(form, STAFF_ONLY);
        several_ids(form, WRITERS);
    }
}

impl RuniqueForm for VoteSiteCard {}
impl RuniqueForm for ForumCategoryCard {}
