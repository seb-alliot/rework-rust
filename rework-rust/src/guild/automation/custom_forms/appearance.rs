//! The look a server gives its public forms: a theme and its own CSS. Both are
//! served as they are on public pages, so only what is known to be harmless is
//! kept. Ported from the bot's `formCustomization.ts`.
use runique::{
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    regex::Captures,
};

use base_writing::sent_values::{cut_text, length};

/// The fonts the public page knows how to load.
const FONTS: [&str; 12] = [
    "Inter",
    "Poppins",
    "Roboto",
    "Montserrat",
    "Open Sans",
    "Lato",
    "Nunito",
    "Raleway",
    "Outfit",
    "Space Grotesk",
    "JetBrains Mono",
    "Playfair Display",
];
const LONGEST_CSS: usize = 20_000;
const LONGEST_TEXT: usize = 2_000;
const LONGEST_LINK: usize = 500;
const ROUNDEST_CORNER: f64 = 32.0;
/// The CSS is cleaned again until nothing changes, this many times at most:
/// removing a piece can bring two halves of a refused word together.
const MOST_PASSES: usize = 10;

static COLOUR: LazyLock<Regex> = LazyLock::new(|| {
    pattern(concat!(
        r"^(#[0-9a-fA-F]{3,8}",
        r"|rgba?\(\s*[0-9.]+\s*,\s*[0-9.]+\s*,\s*[0-9.]+\s*(,\s*[0-9.]+\s*)?\)",
        r"|hsla?\(\s*[0-9.]+\s*,\s*[0-9.]+%\s*,\s*[0-9.]+%\s*(,\s*[0-9.]+\s*)?\))$",
    ))
});
static COMMENT: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?s)/\*.*?\*/"));
/// What is taken out wherever it stands.
static REFUSED: LazyLock<[Regex; 3]> = LazyLock::new(|| {
    [
        pattern(r"(?i)@\s*(import|charset|namespace|document)(?-u:\b)[^;{]*;?"),
        pattern(r"(?i)expression\s*\("),
        pattern(r"(?i)(javascript|vbscript)\s*:"),
    ]
});
/// Declarations taken out up to their `;`, or up to the `}` closing their
/// block, which stays. `position: fixed` and `sticky` would let a form cover
/// the whole screen.
static REFUSED_DECLARATIONS: LazyLock<[Regex; 3]> = LazyLock::new(|| {
    [
        pattern(r"(?i)-moz-binding\s*[^;}]*(?:;|(\}))"),
        pattern(r"(?i)behavior\s*:[^;}]*(?:;|(\}))"),
        pattern(r"(?i)position\s*:\s*(?:fixed|sticky)[^;}]*(?:;|(\}))"),
    ]
});
/// `url(…)`, its target between single quotes, double quotes or none.
static LINK: LazyLock<Regex> =
    LazyLock::new(|| pattern(r#"(?i)url\s*\(\s*(?:'([^)'"]*)'|"([^)'"]*)"|([^)'"]*))\s*\)"#));

fn pattern(written: &str) -> Regex {
    Regex::new(written).expect("the patterns of the form appearance are valid")
}

/// The theme sent, with only the keys known and the values allowed. `None`
/// when nothing of it is kept.
pub fn theme(sent: Option<&Value>) -> Option<Value> {
    let sent = sent?.as_object()?;
    let mut kept = Map::new();
    for key in ["bannerUrl", "logoUrl"] {
        if let Some(link) = image_link(sent.get(key)) {
            kept.insert(key.to_string(), json!(link));
        }
    }
    for key in ["accentColor", "backgroundColor", "cardColor", "textColor"] {
        if let Some(colour) = colour(sent.get(key)) {
            kept.insert(key.to_string(), json!(colour));
        }
    }
    if let Some(font) = sent.get("fontFamily").and_then(Value::as_str)
        && FONTS.contains(&font)
    {
        kept.insert("fontFamily".to_string(), json!(font));
    }
    if let Some(corner) = sent.get("borderRadius").and_then(Value::as_f64) {
        // Rounded as JavaScript does, halves upwards.
        let corner = (corner + 0.5).floor().clamp(0.0, ROUNDEST_CORNER);
        kept.insert("borderRadius".to_string(), json!(corner as i64));
    }
    if let Some(glass) = sent.get("glass").and_then(Value::as_bool) {
        kept.insert("glass".to_string(), json!(glass));
    }
    for key in ["welcomeText", "confirmationText"] {
        if let Some(text) = short_text(sent.get(key)) {
            kept.insert(key.to_string(), json!(text));
        }
    }
    (!kept.is_empty()).then_some(Value::Object(kept))
}

/// The CSS sent, without comments, tags, what loads or runs something, and
/// what would cover the page. Of `url(…)`, only images written in the CSS
/// itself stay: pictures from elsewhere go through the theme. `None` when
/// nothing is left.
pub fn css(sent: Option<&Value>) -> Option<String> {
    let sent = cut_text(sent?.as_str()?, LONGEST_CSS);
    // A comment can split a refused word in two.
    let mut css = COMMENT.replace_all(sent, " ").replace(['<', '>'], "");
    for _ in 0..MOST_PASSES {
        let before = css.clone();
        for refused in REFUSED.iter() {
            css = refused.replace_all(&css, " ").into_owned();
        }
        for refused in REFUSED_DECLARATIONS.iter() {
            css = refused.replace_all(&css, " $1").into_owned();
        }
        css = LINK
            .replace_all(&css, |found: &Captures| {
                let target = (1..=3)
                    .find_map(|group| found.get(group))
                    .map_or("", |target| target.as_str())
                    .trim();
                if target.to_lowercase().starts_with("data:image/") {
                    format!("url(\"{target}\")")
                } else {
                    "none".to_string()
                }
            })
            .into_owned();
        if css == before {
            break;
        }
    }
    let css = css.trim();
    (!css.is_empty()).then(|| css.to_string())
}

fn colour(sent: Option<&Value>) -> Option<&str> {
    let colour = sent?.as_str()?.trim();
    COLOUR.is_match(colour).then_some(colour)
}

/// An `https` link, written as a browser would.
fn image_link(sent: Option<&Value>) -> Option<String> {
    let link = sent?.as_str()?.trim();
    if length(link) > LONGEST_LINK {
        return None;
    }
    let link = reqwest::Url::parse(link).ok()?;
    (link.scheme() == "https").then(|| link.to_string())
}

fn short_text(sent: Option<&Value>) -> Option<&str> {
    let text = cut_text(sent?.as_str()?.trim(), LONGEST_TEXT);
    (!text.is_empty()).then_some(text)
}
