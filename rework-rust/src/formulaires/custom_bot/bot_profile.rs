//! `POST /dashboard/{guild_id}/custom-bot/profile`: the profile of the bot, its
//! status, and the domain of its dashboard. The bot keeps them, and shows the
//! profile on Discord: an image goes to it as a `data:` address.
use runique::{
    forms::fields::BinaryField,
    prelude::{
        serde_json::{Map, Value},
        tokio::{fs::File, io::AsyncReadExt},
        *,
    },
};

use crate::formulaires::shared::refuse;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct BotProfile {
    pub form: Forms,
}

pub const STATUSES: [(&str, &str, &str); 4] = [
    ("ONLINE", "cbx_status_online", "online"),
    ("IDLE", "cbx_status_idle", "idle"),
    ("DND", "cbx_status_dnd", "dnd"),
    ("INVISIBLE", "cbx_status_invisible", "invisible"),
];

pub const ACTIVITIES: [(&str, &str); 6] = [
    ("NONE", "cbx_activity_none"),
    ("PLAYING", "cbx_activity_playing"),
    ("STREAMING", "cbx_activity_streaming"),
    ("LISTENING", "cbx_activity_listening"),
    ("WATCHING", "cbx_activity_watching"),
    ("COMPETING", "cbx_activity_competing"),
];

pub const BIO_MAX: u32 = 190;
const NAME_MAX: u32 = 32;
const ACTIVITY_MAX: u32 = 128;

/// An image: its field, and that of its file. `image_picker.html` draws both.
const IMAGES: [(&str, &str); 2] = [
    ("botAvatarUrl", "botAvatarFile"),
    ("botBannerUrl", "botBannerFile"),
];
/// What the field of an image holds when it isn't a link: the file sent beside
/// it, or the image the bot already has.
const FILE: &str = "file";
const KEPT: &str = "kept";
/// The bot's own limit.
const LARGEST_IMAGE: u64 = 8 * 1024 * 1024;

const STATUS: &str = "botStatus";
const ACTIVITY: &str = "activityType";
const SECRET: &str = "botClientSecret";
/// Emptied, they are taken away.
const TEXTS: [&str; 6] = [
    "botName",
    "botBio",
    "activityText",
    "activityUrl",
    "customDashboardUrl",
    "botClientId",
];

/// The type of an image, read in its first bytes as the bot does.
fn kind_of(bytes: &[u8]) -> Option<&'static str> {
    match bytes {
        _ if bytes.len() < 12 => None,
        [0x89, b'P', b'N', b'G', ..] => Some("png"),
        [0xff, 0xd8, 0xff, ..] => Some("jpeg"),
        [b'G', b'I', b'F', b'8', ..] => Some("gif"),
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => Some("webp"),
        _ => None,
    }
}

async fn is_image(path: &str) -> bool {
    let mut start = [0; 12];
    match File::open(path).await {
        Ok(mut file) => file.read_exact(&mut start).await.is_ok() && kind_of(&start).is_some(),
        Err(_) => false,
    }
}

impl BotProfile {
    pub const NAME: &'static str = "bot_profile";

    fn text(&self, name: &str) -> String {
        self.cleaned(name).unwrap_or_default()
    }

    /// The image sent in the field `name`, as the bot takes it.
    fn image(&self, name: &str) -> Option<String> {
        let kind = kind_of(&self.cleaned::<Vec<u8>>(name)?)?;
        // Runique already wrote the file in base64.
        let content = self.cleaned::<String>(name)?;
        Some(format!("data:image/{kind};base64,{content}"))
    }

    /// What the bot is sent. The fields the page didn't draw, absent from `sent`,
    /// stay as they are.
    pub fn body(&self, sent: &StrMap) -> Value {
        let mut body = Map::new();
        let or_null = |text: String| -> Value { (!text.is_empty()).then_some(text).into() };
        for name in TEXTS {
            if sent.contains_key(name) {
                // A browser sends its line breaks as `\r\n`.
                body.insert(name.into(), or_null(self.text(name).replace("\r\n", "\n")));
            }
        }
        for name in [STATUS, ACTIVITY, SECRET] {
            let text = self.text(name);
            if !text.is_empty() {
                body.insert(name.into(), text.into());
            }
        }
        for (name, file) in IMAGES {
            let link = self.text(name);
            if let Some(image) = self.image(file).filter(|_| link == FILE) {
                body.insert(name.into(), image.into());
            } else if link != KEPT && sent.contains_key(name) {
                body.insert(name.into(), or_null(link));
            }
        }
        body.into()
    }
}

impl FormAccess for BotProfile {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        // Drawn by the page, beside a preview that follows them.
        form.field(&TextField::plaintext("botName").max_length(NAME_MAX, ""));
        form.field(&TextField::plaintext("botBio").max_length(BIO_MAX, ""));
        form.field(&TextField::plaintext("activityText").max_length(ACTIVITY_MAX, ""));
        for name in ["activityUrl", "customDashboardUrl", "botClientId", SECRET] {
            form.field(&HiddenField::new(name));
        }
        let mut statuses = ChoiceField::new(STATUS);
        for (value, ..) in STATUSES {
            statuses = statuses.add_choice(value, "");
        }
        form.field(&statuses);
        let mut activities = ChoiceField::new(ACTIVITY);
        for (value, _) in ACTIVITIES {
            activities = activities.add_choice(value, "");
        }
        form.field(&activities);
        for (name, file) in IMAGES {
            form.field(&HiddenField::new(name));
            form.field(&BinaryField::new(file).max_size(LARGEST_IMAGE));
        }
    }
}

#[async_trait]
impl RuniqueForm for BotProfile {
    async fn clean_field(&mut self, name: &str) -> bool {
        for (link, file) in IMAGES {
            // Until the form is accepted, the value of a file is where it waits.
            let path = self.text(file);
            if name == file && !path.is_empty() && !is_image(&path).await {
                return refuse(self.forms_mut(), file, "dashboard.imgp_unsupported");
            }
            let is_lost = name == link && self.text(link) == FILE && path.is_empty();
            if is_lost && !self.forms().errors().contains_key(file) {
                return refuse(self.forms_mut(), link, "dashboard.imgp_unreadable");
            }
        }
        true
    }
}
