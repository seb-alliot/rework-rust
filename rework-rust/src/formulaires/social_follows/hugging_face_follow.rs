//! `POST /api/dashboard/guilds/{guild_id}/social-follows/huggingface`: a
//! repository or an author of Hugging Face
//! (`guild::social_follows::hugging_face_changes::save`, which gives
//! `guild_id`). One that isn't followed yet goes to the bot.
use runique::{prelude::*, translation::t};

use crate::{
    common::sent_values::cut,
    entities::hugging_face_follow,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

const LONGEST_MESSAGE: usize = 500;
const INVALID_TARGET: &str = "api.hugging_face_target_invalid";

const MODEL: &str = "MODEL";
const DATASET: &str = "DATASET";
const SPACE: &str = "SPACE";
const AUTHOR: &str = "AUTHOR";

static HUB_ADDRESS: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(?i)huggingface\.co/(?:(datasets|spaces)/)?([^?#\s]+)"));
static NAME: LazyLock<Regex> = LazyLock::new(|| pattern(r"^[A-Za-z0-9][A-Za-z0-9._-]{0,95}$"));
static ROLE: LazyLock<Regex> = LazyLock::new(|| pattern(r"^(?:<@&([0-9]{5,})>|([0-9]{5,}))$"));

fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("the patterns of the follows are valid")
}

#[form(schema = hugging_face_follow, fields = [kind, target, discord_channel_id, mention, message])]
pub struct HuggingFaceFollow;

impl HuggingFaceFollow {
    pub const NAME: &'static str = "follow";

    /// What is followed: its kind, and `owner/name` or the name of an author.
    /// The kind an address of the Hub tells wins over the one chosen.
    fn target(&self) -> Option<(&'static str, String)> {
        let chosen = self.cleaned::<String>("kind")?;
        let mut kind = [MODEL, DATASET, SPACE, AUTHOR]
            .into_iter()
            .find(|kind| *kind == chosen)?;
        let mut target = self.cleaned::<String>("target")?;
        let address = HUB_ADDRESS.captures(&target).map(|found| {
            let section = found.get(1).map(|name| name.as_str().to_ascii_lowercase());
            // The pages of a repository, `/tree/main`, only keep `owner/name`.
            let parts: Vec<&str> = found[2].split('/').take(2).collect();
            (section, parts.join("/"))
        });
        if let Some((section, path)) = address {
            kind = match section.as_deref() {
                Some("datasets") => DATASET,
                Some(_) => SPACE,
                None if path.contains('/') => MODEL,
                None => AUTHOR,
            };
            target = path;
        }
        let target = target.strip_prefix('@').unwrap_or(&target);
        let target = target.trim_end_matches('/');
        let names: Vec<&str> = target.split('/').collect();
        let expected = if kind == AUTHOR { 1 } else { 2 };
        let is_valid = names.len() == expected && names.iter().all(|name| NAME.is_match(name));
        is_valid.then(|| (kind, target.to_string()))
    }
}

/// Who an alert notifies, as Discord reads it: everyone, those online, or a
/// role. Anything else would notify nobody, and isn't kept.
fn mention_in(sent: &str) -> Option<String> {
    let sent = sent.trim();
    if matches!(sent, "@everyone" | "@here") {
        return Some(sent.to_string());
    }
    let role = ROLE.captures(sent)?;
    let role_id = role.get(1).or_else(|| role.get(2))?;
    Some(format!("<@&{}>", role_id.as_str()))
}

#[async_trait]
impl RuniqueForm for HuggingFaceFollow {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        for name in ["kind", "target"] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(t(INVALID_TARGET).as_ref()));
            }
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if let Some(sent) = self.cleaned::<String>(name) {
            match name {
                "mention" => {
                    self.add_value(name, &mention_in(&sent).unwrap_or_default());
                }
                "message" => {
                    self.add_value(name, cut(&sent, LONGEST_MESSAGE));
                }
                _ => {}
            }
        }
        true
    }

    async fn clean(&mut self) -> Result<(), StrMap> {
        let Some((kind, target)) = self.target() else {
            let why = t(INVALID_TARGET).into_owned();
            return Err(StrMap::from([("target".to_string(), why)]));
        };
        self.add_value("kind", kind).add_value("target", &target);
        Ok(())
    }
}
