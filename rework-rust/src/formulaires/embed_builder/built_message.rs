//! `POST /dashboard/{guild_id}/embed-builder/send`: a message and its embed, which the
//! bot sends or puts in place of one of its own.
use base64::{Engine, engine::general_purpose::STANDARD};
use runique::{
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    translation::t,
};

use form_shared::{
    refuse_saying,
    settings_parts::{ON, field_text, ids_sent, several_ids, toggle},
};

/// The fields of the embed, by their number, in the order they are written.
const ORDER: &str = "field";
const MESSAGE: [&str; 3] = ["channelId", "messageId", "content"];
const EMBED: [&str; 11] = [
    "title",
    "description",
    "color",
    "thumbnailUrl",
    "imageUrl",
    "url",
    "authorName",
    "authorIconUrl",
    "authorUrl",
    "footerText",
    "footerIconUrl",
];
/// What shows by itself: a color or an address alone is no embed.
const SHOWN: [&str; 6] = [
    "title",
    "description",
    "authorName",
    "footerText",
    "imageUrl",
    "thumbnailUrl",
];
const TIMESTAMP: &str = "timestamp";
const IMAGE: &str = "imageUrl";
/// A banner of the studio, in place of the address of an image.
const BANNER: &str = "banner";
/// How an image itself starts, where the bot reads its address.
const IMAGE_ITSELF: &str = "data:";
/// What the bot takes.
const LARGEST_BANNER_MB: u64 = 8;
/// The largest size `/banners` draws.
const WIDEST_BANNER: (u32, u32) = (1920, 1080);

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct BuiltMessage {
    pub form: Forms,
}

impl BuiltMessage {
    pub const NAME: &'static str = "built_message";

    /// Whether it takes the place of a message already sent.
    pub fn is_edit(&self) -> bool {
        !field_text(&self.form, "messageId").is_empty()
    }

    /// The text that says why it can't be sent. `sent`: everything the form holds, for
    /// the fields of the embed.
    pub fn refusal(&self, sent: &StrMap) -> Option<&'static str> {
        let fields = self.fields(sent);
        let is_blank = |field: &Value, part: &str| {
            let part = field[part].as_str().unwrap_or_default();
            part.trim().is_empty()
        };
        let is_unfinished = |field: &Value| is_blank(field, "name") || is_blank(field, "value");
        if fields.iter().any(is_unfinished) {
            return Some("embed_builder_err_empty_field");
        }
        let is_empty = field_text(&self.form, "content").is_empty() && !self.has_embed(&fields);
        is_empty.then_some("embed_builder_err_no_content")
    }

    /// What the bot reads: what is left empty isn't there.
    pub fn body(&self, sent: &StrMap) -> Value {
        let form = &self.form;
        let mut body = json!({
            "channelId": field_text(form, "channelId"),
            "messageId": self.is_edit().then(|| field_text(form, "messageId")),
        });
        let content = field_text(form, "content");
        if !content.is_empty() {
            body["content"] = json!(content);
        }
        let fields = self.fields(sent);
        if !self.has_embed(&fields) {
            return body;
        }
        let mut embed = Map::new();
        for name in EMBED {
            let text = self.as_written(name);
            if !text.is_empty() {
                embed.insert(name.to_string(), json!(text));
            }
        }
        if field_text(form, TIMESTAMP) == ON {
            embed.insert(TIMESTAMP.to_string(), json!(true));
        }
        if !fields.is_empty() {
            embed.insert("fields".to_string(), json!(fields));
        }
        body["embed"] = Value::Object(embed);
        body
    }

    fn has_embed(&self, fields: &[Value]) -> bool {
        !fields.is_empty() || SHOWN.iter().any(|name| !self.as_written(name).is_empty())
    }

    /// With the spaces around it, which the bot sends too.
    fn as_written(&self, name: &str) -> &str {
        let field = self.form.fields().get(name);
        field.map(|field| field.value()).unwrap_or_default()
    }

    fn fields(&self, sent: &StrMap) -> Vec<Value> {
        let part = |at: &str, name: &str| {
            let part = sent.get(&format!("field_{at}_{name}"));
            part.cloned().unwrap_or_default()
        };
        let order = ids_sent(&self.form, ORDER);
        let fields = order.iter().map(|at| {
            json!({
                "name": part(at, "name"),
                "value": part(at, "value"),
                "inline": part(at, "inline") == ON,
            })
        });
        fields.collect()
    }
}

impl FormAccess for BuiltMessage {
    impl_form_access!();

    // Drawn by the page.
    fn register_fields(form: &mut Forms) {
        for name in MESSAGE.into_iter().chain(EMBED) {
            form.field(&TextField::plaintext(name));
        }
        toggle(form, TIMESTAMP);
        several_ids(form, ORDER);
        // After `imageUrl`, which it fills once it is checked.
        form.field(
            &MediaField::image(BANNER)
                .allowed_extensions(vec!["png"])
                .max_files(1)
                .max_size(FileSize::mb(LARGEST_BANNER_MB))
                .max_dimensions(WIDEST_BANNER.0, WIDEST_BANNER.1),
        );
    }
}

#[async_trait]
impl RuniqueForm for BuiltMessage {
    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = field_text(&self.form, name).to_string();
        let unreadable = || t("dashboard.imgp_unreadable").into_owned();
        match name {
            // An image comes as a file, whose field checks it.
            IMAGE if sent.starts_with(IMAGE_ITSELF) => {
                refuse_saying(&mut self.form, name, unreadable())
            }
            // Read while it waits: the form isn't saved, and the file goes with the request.
            BANNER if !sent.is_empty() => match tokio::fs::read(&sent).await {
                Ok(image) => {
                    let image = format!("data:image/png;base64,{}", STANDARD.encode(image));
                    self.add_value(IMAGE, &image);
                    true
                }
                Err(error) => {
                    tracing::warn!(%error, "bannière d'un message illisible");
                    refuse_saying(&mut self.form, name, unreadable())
                }
            },
            _ => true,
        }
    }
}
