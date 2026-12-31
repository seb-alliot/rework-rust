//! The files that aren't what their name says: a program under another extension, or an image
//! Discord couldn't read.
// Bot: fileExtensionFilter.ts, `detectDisguise`, `sniffExecutable`.
use reqwest::{Client, header::RANGE};
use runique::{
    prelude::{Duration, LazyLock, tracing},
    translation::Lang,
};
use twilight_model::channel::Attachment;

use forms_file_filters::file_lists::GROUPS;
use guild_moderation::bot_texts::said;

const PATIENCE: Duration = Duration::from_secs(4);
/// The first bytes of a program, and the text that names it.
const PROGRAMS: [(&[u8], &str); 5] = [
    (b"MZ", "x7_fileext_exe_windows"),
    (b"\x7FELF", "x7_fileext_exe_linux"),
    (&[0xCF, 0xFA, 0xED, 0xFE], "x7_fileext_exe_macos"),
    (&[0xFE, 0xED, 0xFA, 0xCF], "x7_fileext_exe_macos"),
    (&[0xCA, 0xFE, 0xBA, 0xBE], "x7_fileext_exe_macos"),
];
const LONGEST_START: usize = 4;
/// Images Discord never measures.
const UNMEASURED: [&str; 2] = ["svg", "ico"];

static HTTP: LazyLock<Client> = LazyLock::new(|| {
    Client::builder()
        .user_agent("Kotbo")
        .timeout(PATIENCE)
        .build()
        .expect("the HTTP client can be built")
});

/// What the file really is; `None` when nothing says it lies.
pub(super) async fn of(file: &Attachment, extension: &str, lang: Lang) -> Option<String> {
    let is_in = |group: &str| {
        let mut groups = GROUPS.iter();
        groups.any(|(name, extensions)| *name == group && extensions.contains(&extension))
    };
    let is_video = is_in("VIDEOS");
    let is_measured = is_video || (is_in("IMAGES") && !UNMEASURED.contains(&extension));
    if is_measured && (file.width.is_none() || file.height.is_none()) {
        let kind = if is_video {
            "x7_fileext_kind_video"
        } else {
            "x7_fileext_kind_image"
        };
        let kind = said(lang, kind, &[]);
        let values = [("ext", extension), ("kind", kind.as_str())];
        return Some(said(lang, "x7_fileext_unreadable", &values));
    }
    // It says what it is.
    if is_in("EXECUTABLES") {
        return None;
    }
    let start = start_of(&file.url).await.unwrap_or_else(|error| {
        let error = error.without_url();
        tracing::debug!(%error, "début d'un fichier illisible");
        Vec::new()
    });
    let (_, program) = PROGRAMS
        .iter()
        .find(|(first, _)| start.starts_with(first))?;
    let program = said(lang, program, &[]);
    let shown = if extension.is_empty() {
        said(lang, "x7_fileext_no_extension", &[])
    } else {
        extension.to_string()
    };
    let values = [("executable", program.as_str()), ("ext", shown.as_str())];
    Some(said(lang, "x7_fileext_disguised", &values))
}

/// Its first bytes, without downloading the rest.
async fn start_of(address: &str) -> Result<Vec<u8>, reqwest::Error> {
    let asked = HTTP.get(address).header(RANGE, "bytes=0-15").send().await?;
    let mut answer = asked.error_for_status()?;
    let mut start = Vec::new();
    while start.len() < LONGEST_START
        && let Some(part) = answer.chunk().await?
    {
        start.extend_from_slice(&part);
    }
    Ok(start)
}
