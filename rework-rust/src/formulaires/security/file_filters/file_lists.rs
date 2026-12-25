//! The files a filter names: the families the bot knows.
use runique::prelude::*;

use form_shared::once_each;

const MOST_EXTENSIONS: usize = 50;
const LONGEST_EXTENSION: usize = 10;

/// The extensions a rule names together, as the bot knows them.
pub const GROUPS: [(&str, &[&str]); 6] = [
    (
        "EXECUTABLES",
        &[
            "exe", "msi", "msp", "bat", "cmd", "com", "scr", "pif", "cpl", "ps1", "psm1", "vbs",
            "vbe", "js", "jse", "wsf", "wsh", "hta", "jar", "apk", "xapk", "ipa", "app", "dmg",
            "pkg", "deb", "rpm", "sh", "run", "bin", "elf", "lnk", "reg", "gadget", "appx", "msix",
            "dll", "sys",
        ],
    ),
    (
        "IMAGES",
        &[
            "png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "svg", "heic", "heif",
            "avif", "ico",
        ],
    ),
    (
        "VIDEOS",
        &[
            "mp4", "mov", "webm", "mkv", "avi", "wmv", "flv", "m4v", "3gp", "mpeg", "mpg",
        ],
    ),
    (
        "AUDIO",
        &[
            "mp3", "wav", "ogg", "flac", "m4a", "aac", "opus", "wma", "mid", "midi",
        ],
    ),
    (
        "ARCHIVES",
        &[
            "zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz", "zst", "iso", "img", "cab", "lz",
            "lzma",
        ],
    ),
    (
        "DOCUMENTS",
        &[
            "pdf", "doc", "docx", "docm", "xls", "xlsx", "xlsm", "ppt", "pptx", "pptm", "odt",
            "ods", "odp", "rtf", "txt", "csv", "md", "epub", "html", "htm", "xml", "json",
        ],
    ),
];

/// The extensions of a text that separates them with commas or spaces: in lower
/// case, without their dot, each once.
pub fn extensions_in(sent: &str) -> Vec<String> {
    let written = sent.split(|letter: char| letter == ',' || letter.is_whitespace());
    let extensions = written.filter_map(|extension| {
        let extension = extension.trim().to_lowercase();
        let extension = extension.strip_prefix('.').unwrap_or(&extension);
        let is_one = (1..=LONGEST_EXTENSION).contains(&extension.len())
            && extension.bytes().all(|byte| byte.is_ascii_alphanumeric());
        is_one.then(|| extension.to_string())
    });
    let mut extensions = once_each(extensions);
    extensions.truncate(MOST_EXTENSIONS);
    extensions
}

/// The field `name`, a box for each family. Their label is the page's.
pub(super) fn families(name: &str) -> ChoiceField {
    GROUPS
        .iter()
        .fold(ChoiceField::new(name).multiple(), |field, (family, _)| {
            field.add_choice(family, "")
        })
}
