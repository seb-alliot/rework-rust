//! `POST /dashboard/{guild_id}/social-networks/{network}/follows/save`: what the server
//! follows on YouTube, Twitch or GitHub, new or not. The bot writes it, in a table of its
//! own for each. The fields are those of the three: a form only sends its own. Hugging Face
//! has `HuggingFaceFollow`.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use form_shared::settings_parts::{ON, field_text, id_sent, toggle};

/// What names a follow.
const KEYS: [&str; 3] = ["query", "streamerName", "repo"];
const MAY_BE_EMPTY: [&str; 10] = [
    "discordChannelId",
    "mention",
    "branch",
    "liveMessage",
    "videoMessage",
    "shortMessage",
    "commitMessage",
    "releaseMessage",
    "pullRequestMessage",
    "issueMessage",
];
const SWITCHES: [&str; 4] = [
    "notifyCommits",
    "notifyReleases",
    "notifyPullRequests",
    "notifyIssues",
];

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct FollowSettings {
    pub form: Forms,
}

impl FollowSettings {
    pub const NAME: &'static str = "follow";

    /// What the route of each network reads: it leaves the fields of the others.
    pub fn body(&self) -> Value {
        let form = &self.form;
        let mut body = json!({});
        for name in KEYS {
            body[name] = json!(field_text(form, name));
        }
        // One left empty is the bot's own choice.
        for name in MAY_BE_EMPTY {
            body[name] = id_sent(form, name);
        }
        for name in SWITCHES {
            body[name] = json!(field_text(form, name) == ON);
        }
        body
    }
}

impl FormAccess for FollowSettings {
    impl_form_access!();

    // Drawn by the page: its lists keep what is saved, even gone from Discord.
    fn register_fields(form: &mut Forms) {
        for name in KEYS.into_iter().chain(MAY_BE_EMPTY) {
            form.field(&TextField::plaintext(name));
        }
        for name in SWITCHES {
            toggle(form, name);
        }
    }
}

impl RuniqueForm for FollowSettings {}
