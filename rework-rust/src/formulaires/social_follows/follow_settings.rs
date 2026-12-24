//! `POST /dashboard/{guild_id}/social-networks/{network}/follows/save`: what the server
//! follows on a network, new or not. The fields are those of every network: a form
//! only sends its own.
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::formulaires::shared::settings_parts::{ON, id_sent, toggle, written};

/// What names a follow: `kind` too at Hugging Face.
const KEYS: [&str; 5] = ["query", "streamerName", "repo", "target", "kind"];
const MAY_BE_EMPTY: [&str; 11] = [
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
    "message",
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

    pub fn names(&self, key: &str) -> bool {
        !written(&self.form, key).is_empty()
    }

    /// What the route of each network reads: it leaves the fields of the others.
    pub fn body(&self) -> Value {
        let form = &self.form;
        let mut body = json!({});
        for name in KEYS {
            body[name] = json!(written(form, name));
        }
        // One left empty is the bot's own choice.
        for name in MAY_BE_EMPTY {
            body[name] = id_sent(form, name);
        }
        for name in SWITCHES {
            body[name] = json!(written(form, name) == ON);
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
