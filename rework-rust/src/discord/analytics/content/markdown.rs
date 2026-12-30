//! How a message is written: bold, quotes, code… Emojis, mentions and addresses are taken
//! out before looking for italics, as they hold `_` and `*` of their own.
use runique::prelude::{LazyLock, Regex};

use super::patterns::{ADDRESS, MENTION, NOT_SPACE_NOR, SERVER_EMOJI, SPACES, pattern};
use crate::waiting::ContentDay;

/// The start of a line, for JavaScript.
const LINE: &str = r"(?:\A|[\n\r\x{2028}\x{2029}])";

static MASKED_LINK: LazyLock<Regex> = LazyLock::new(|| {
    pattern(&format!(
        r"\[[^\]\n]+\]\({SPACES}<?https?://{NOT_SPACE_NOR})]]+>?{SPACES}\)"
    ))
});
static CODE_BLOCK: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?s:```.+?```)"));
static ANY_CODE_BLOCK: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?s:```.*?```)"));
static CODE: LazyLock<Regex> = LazyLock::new(|| pattern(r"`[^`\n]+`"));
static ANY_CODE: LazyLock<Regex> = LazyLock::new(|| pattern(r"`[^`\n]*`"));

static QUOTE: LazyLock<Regex> = LazyLock::new(|| starting(">{1,3} ?"));
static HEADING: LazyLock<Regex> = LazyLock::new(|| starting("#{1,3} "));
static SUBTEXT: LazyLock<Regex> = LazyLock::new(|| starting("-# "));
static LIST: LazyLock<Regex> = LazyLock::new(|| starting(r"(?:[-*]|[0-9]{1,3}\.) +"));

static SPOILER: LazyLock<Regex> = LazyLock::new(|| pattern(r"\|\|[^|]+?\|\|"));
static STRIKE: LazyLock<Regex> = LazyLock::new(|| around("~~", '~'));
static BOLD_ITALIC: LazyLock<Regex> = LazyLock::new(|| around(r"\*\*\*", '*'));
static ANY_BOLD_ITALIC: LazyLock<Regex> = LazyLock::new(|| pattern(r"\*\*\*[^*\n]+?\*\*\*"));
static BOLD: LazyLock<Regex> = LazyLock::new(|| around(r"\*\*", '*'));
static ANY_BOLD: LazyLock<Regex> = LazyLock::new(|| pattern(r"\*\*[^*\n]+?\*\*"));
static UNDERLINE: LazyLock<Regex> = LazyLock::new(|| around("__", '_'));
static ANY_UNDERLINE: LazyLock<Regex> = LazyLock::new(|| pattern(r"__[^_\n]+?__"));
/// Not stuck to a word, as in `snake_case` and `2*3*4`.
static STAR_ITALIC: LazyLock<Regex> = LazyLock::new(|| alone('*', r"[^0-9A-Za-z_*]"));
static LINE_ITALIC: LazyLock<Regex> = LazyLock::new(|| alone('_', r"[^0-9A-Za-z_]"));

/// A line that starts with `mark`, then something.
fn starting(mark: &str) -> Regex {
    pattern(&format!("{LINE}{SPACES}{mark}{NOT_SPACE_NOR}]]"))
}

/// Words between two `mark`, made of `sign`, without a space after the first.
fn around(mark: &str, sign: char) -> Regex {
    pattern(&format!(
        r"{mark}{NOT_SPACE_NOR}{sign}]][^{sign}\n]*?{mark}"
    ))
}

/// Words between two `sign`, without a space inside the ends nor a letter outside.
fn alone(sign: char, outside: &str) -> Regex {
    let end = format!("{NOT_SPACE_NOR}{sign}]]");
    pattern(&format!(
        r"(?:\A|{outside})[{sign}]{end}(?:[^{sign}\n]*{end})?[{sign}](?:\z|{outside})"
    ))
}

/// Counts one for each style the message has.
pub(super) fn count_styles(content: &str, counts: &mut ContentDay) {
    let one = |found: bool| i32::from(found);
    let without = |pattern: &Regex, text: &str| pattern.replace_all(text, " ").into_owned();

    counts.md_masked_link = one(MASKED_LINK.is_match(content));
    counts.md_code_block = one(CODE_BLOCK.is_match(content));
    let mut rest = without(&ANY_CODE_BLOCK, content);
    counts.md_inline_code = one(CODE.is_match(&rest));
    for out in [&*ANY_CODE, &*SERVER_EMOJI, &*MENTION, &*ADDRESS] {
        rest = without(out, &rest);
    }

    counts.md_quote = one(QUOTE.is_match(&rest));
    counts.md_heading = one(HEADING.is_match(&rest));
    counts.md_subtext = one(SUBTEXT.is_match(&rest));
    counts.md_list = one(LIST.is_match(&rest));
    counts.md_spoiler = one(SPOILER.is_match(&rest));
    counts.md_strike = one(STRIKE.is_match(&rest));

    let is_both = BOLD_ITALIC.is_match(&rest);
    rest = without(&ANY_BOLD_ITALIC, &rest);
    counts.md_bold = one(is_both || BOLD.is_match(&rest));
    rest = without(&ANY_BOLD, &rest);
    counts.md_underline = one(UNDERLINE.is_match(&rest));
    rest = without(&ANY_UNDERLINE, &rest);
    let is_italic = is_both || STAR_ITALIC.is_match(&rest) || LINE_ITALIC.is_match(&rest);
    counts.md_italic = one(is_italic);

    let styles = [
        counts.md_masked_link,
        counts.md_code_block,
        counts.md_inline_code,
        counts.md_quote,
        counts.md_heading,
        counts.md_subtext,
        counts.md_list,
        counts.md_spoiler,
        counts.md_strike,
        counts.md_bold,
        counts.md_underline,
        counts.md_italic,
    ];
    counts.with_markdown = one(styles.contains(&1));
}
