//! `POST /dashboard/{guild_id}/leveling/import`: the ranking of another bot, from a
//! file, from captures, or read by the bot at the other bot's.
use base64::{Engine, engine::general_purpose::STANDARD};
use runique::{
    forms::fields::BinaryField,
    prelude::{serde_json::Value, *},
};

use form_shared::settings_parts::field_text;

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct RankingImport {
    pub form: Forms,
}

/// The form reads the captures itself.
const CAPTURES: &str = "captures";
const MOST_CAPTURES: usize = 8;
const LARGEST_CAPTURE_MB: u64 = 5;

/// What is asked.
#[derive(Clone, Copy, PartialEq)]
pub enum Deed {
    /// Has the captures and the text read, to be checked by the member.
    Read,
    /// Counts what the import would change.
    Try,
    Import,
}

impl RankingImport {
    pub const NAME: &'static str = "ranking";
    /// Written, or in a file.
    pub const FROM_FILE: &'static str = "file";
    const SOURCES: [&'static str; 6] =
        [Self::FROM_FILE, "ai", "mee6", "draftbot", "lurkr", "tatsu"];

    pub fn deed(&self) -> Deed {
        match field_text(&self.form, "deed") {
            "read" => Deed::Read,
            "real" => Deed::Import,
            _ => Deed::Try,
        }
    }

    pub fn source(&self) -> &str {
        field_text(&self.form, "source")
    }

    pub fn api_key(&self) -> &str {
        field_text(&self.form, "apiKey")
    }

    pub fn text(&self) -> &str {
        field_text(&self.form, "text")
    }

    /// The JSON of the file, else what is written.
    pub fn json(&self) -> String {
        match self.cleaned::<Vec<u8>>("file") {
            Some(file) => {
                let file = String::from_utf8_lossy(&file);
                file.trim_start_matches('\u{feff}').to_string()
            }
            None => field_text(&self.form, "json").to_string(),
        }
    }

    /// Where the captures wait: once the form is checked, their fields say where
    /// they would be kept, which they aren't.
    pub fn captures(&self) -> Vec<String> {
        let paths = field_text(&self.form, CAPTURES).split(',').map(str::trim);
        paths
            .filter(|path| !path.is_empty())
            .map(str::to_string)
            .collect()
    }
}

/// The captures at `paths`, as the bot takes them. Only those of a form that was
/// accepted: it checked where they are.
pub async fn read_captures(paths: &[String]) -> std::io::Result<Vec<Value>> {
    let mut captures = Vec::new();
    for path in paths {
        let kind = match path.rsplit('.').next() {
            Some("png") => "image/png",
            Some("webp") => "image/webp",
            Some("gif") => "image/gif",
            _ => "image/jpeg",
        };
        let bytes = tokio::fs::read(path).await?;
        // Moved, not copied: a capture weighs several megabytes.
        captures.push(Value::from_iter([
            ("mediaType", Value::from(kind)),
            ("data", STANDARD.encode(bytes).into()),
        ]));
    }
    Ok(captures)
}

impl FormAccess for RankingImport {
    impl_form_access!();

    // Drawn by the page.
    fn register_fields(form: &mut Forms) {
        let mut sources = RadioField::new("source");
        for source in Self::SOURCES {
            sources = sources.add_choice(source, "");
        }
        form.field(&sources);
        form.field_required("source", true);
        // No size limit of its own, as in the bot: only `RUNIQUE_MAX_UPLOAD_MB` applies.
        form.field(&BinaryField::new("file"));
        form.field(&TextField::plaintext("json"));
        form.field(
            &MediaField::image(CAPTURES)
                .allowed_extensions(vec!["png", "jpg", "jpeg", "webp", "gif"])
                .max_files(MOST_CAPTURES)
                .max_size(FileSize::mb(LARGEST_CAPTURE_MB)),
        );
        form.field(&TextField::plaintext("text"));
        form.field(&TextField::plaintext("apiKey"));
        // The three buttons.
        let mut deeds = RadioField::new("deed");
        for deed in ["read", "dry", "real"] {
            deeds = deeds.add_choice(deed, "");
        }
        form.field(&deeds);
        form.field_required("deed", true);
    }
}

impl RuniqueForm for RankingImport {}
