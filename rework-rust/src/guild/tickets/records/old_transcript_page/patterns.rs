//! What the old writer put around each part of a message.
use runique::prelude::{LazyLock, Regex};

macro_rules! patterns {
    ($($name:ident = $pattern:literal;)*) => {
        $(pub(super) static $name: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new($pattern).expect("the pattern of an old transcript is valid")
        });)*
    };
}

patterns! {
    AVATAR = r#"<img class="avatar" src="([^"]*?)""#;
    USERNAME = r#"<span class="username"[^>]*>([^<]*)</span>"#;
    TIMESTAMP = r#"<span class="timestamp">([^<]*)</span>"#;
    TEXT = r#"(?s)<div class="message-text">(.*?)</div>"#;
    PICTURE = r#"<img src="([^"]*?)" class="discord-img""#;
    USER_MENTION = r#"<span class="mention">(@[^<]*)</span>"#;
    CHANNEL_MENTION = r#"<span class="mention">(#[^<]*)</span>"#;
    INLINE_CODE = r#"<code class="inline-code">([^<]*)</code>"#;
    CODE_BLOCK = r"(?s)<pre><code[^>]*>(.*?)</code></pre>";
    STRONG = r"<strong>(.*?)</strong>";
    EMPHASIS = r"<em>(.*?)</em>";
    UNDERLINED = r"<u>(.*?)</u>";
    DELETED = r"<del>(.*?)</del>";
    LINK = r#"<a[^>]*href="([^"]*)"[^>]*>[^<]*</a>"#;
    EMOJI = r#"<img[^>]*class="discord-emoji"[^>]*alt="([^"]*)"[^>]*/?>"#;
    LINE_BREAK = r"<br\s*/?>";
    TAG = r"<[^>]+>";
    V2_TEXT = r#"(?s)<div class="v2-text">(.*?)</div>"#;
    V2_HEADING = r#"(?s)<span class="v2-heading v2-h([0-9])">(.*?)</span>"#;
    V2_SUBTEXT = r#"(?s)<span class="v2-subtext">(.*?)</span>"#;
    COLOR = r#"border-left-color:\s*([^"]+)"#;
    AUTHOR_ICON = r#"<img class="discord-embed-author-icon" src="([^"]*?)""#;
    AUTHOR_LINK = r#"<a class="discord-embed-author-link" href="([^"]*?)"[^>]*>([^<]*)</a>"#;
    AUTHOR_NAME = r#"(?s)<div class="discord-embed-author">.*?<span>([^<]*)</span>"#;
    TITLE_LINK = r#"<div class="discord-embed-title">\s*<a href="([^"]*?)"[^>]*>([^<]*)</a>"#;
    TITLE = r#"<div class="discord-embed-title">\s*([^<]+)"#;
    DESCRIPTION = r#"(?s)<div class="discord-embed-description">(.*?)</div>"#;
    FIELD = r#"(?s)<div class="discord-embed-field\s*(inline)?\s*">\s*<div class="discord-embed-field-name">([^<]*)</div>\s*<div class="discord-embed-field-value">(.*?)</div>"#;
    THUMBNAIL = r#"<img class="discord-embed-thumbnail" src="([^"]*?)""#;
    IMAGE = r#"<img class="discord-embed-image" src="([^"]*?)""#;
    FOOTER_TEXT = r#"(?s)<span class="discord-embed-footer-text">\s*(.*?)\s*</span>"#;
    FOOTER_ICON = r#"<img class="discord-embed-footer-icon" src="([^"]*?)""#;
    FOOTER_DATE = r"\s*•\s*.*$";
    OLD_DATE = r"(?i)^([0-9]{1,2})\s+([a-zéû]+)\.?\s+([0-9]{4})(?:,|\s+à)?\s+([0-9]{1,2}):([0-9]{2})$";
}
