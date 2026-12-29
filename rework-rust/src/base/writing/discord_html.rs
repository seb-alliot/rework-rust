//! A message written for Discord, drawn in a page: its format becomes tags,
//! and nothing of what its author wrote is read as one.
//!
//! What must stay as it is (a block of code, an address, an emoji, a name) is
//! drawn first and set aside; the format applies to the rest.
use crate::html::escaped;

/// Around the place of a piece set aside. Private characters: they are taken
/// out of what is written.
const OPENS: char = '\u{E000}';
const CLOSES: char = '\u{E001}';

const MENTION: &str = "dc-mention font-semibold text-sky-400 px-1.5 py-0.5 bg-sky-500/10 rounded";
const LINK: &str = "dc-link text-sky-400 hover:underline";
const CODE: &str = "dc-code px-1.5 py-0.5 rounded bg-zinc-800 font-mono text-sm";
const BLOCK: &str = "dc-pre p-3 my-2 rounded bg-zinc-800 font-mono text-sm overflow-x-auto";
const EMOJI: &str = "dc-emoji inline-block h-[1.375em] w-auto align-middle mx-[0.15em]";

/// The format written between two marks, and its tag. The longest marks first:
/// `**` isn't two `*`.
const STYLES: [(&str, &str); 4] = [("**", "strong"), ("*", "em"), ("__", "u"), ("~~", "del")];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mentioned {
    Member,
    Role,
    Channel,
}

/// `text` as a page shows it. `name_of` tells who and what it mentions, by
/// identifier.
pub fn drawn(text: &str, name_of: impl Fn(Mentioned, &str) -> Option<String>) -> String {
    let mut pieces = Vec::new();
    let text = text.replace([OPENS, CLOSES], "");
    let text = with_blocks(&text, &mut pieces);
    let text = with_code(&text, &mut pieces);
    let text = with_links(&text, &mut pieces);
    let text = with_tags(&text, &name_of, &mut pieces);
    let text = STYLES
        .iter()
        .fold(escaped(&text), |text, (mark, tag)| styled(&text, mark, tag));
    let lines: Vec<String> = text.split('\n').map(line).collect();
    put_back(&lines.join("\n"), &pieces)
}

/// The members `text` mentions.
pub fn members_in(text: &str) -> Vec<&str> {
    text.split('<')
        .skip(1)
        .filter_map(|after| after.split_once('>'))
        .filter_map(|(inside, _)| mention_in(inside))
        .filter(|(kind, _)| *kind == Mentioned::Member)
        .map(|(_, id)| id)
        .collect()
}

/// Sets `drawn` aside and writes its place.
fn set_aside(drawn: String, out: &mut String, pieces: &mut Vec<String>) {
    out.push(OPENS);
    out.push_str(&pieces.len().to_string());
    out.push(CLOSES);
    pieces.push(drawn);
}

fn put_back(text: &str, pieces: &[String]) -> String {
    let mut parts = text.split(OPENS);
    let mut out = parts.next().unwrap_or_default().to_string();
    for part in parts {
        let Some((place, after)) = part.split_once(CLOSES) else {
            continue;
        };
        let piece = place.parse::<usize>().ok().and_then(|at| pieces.get(at));
        out.push_str(piece.map_or("", String::as_str));
        out.push_str(after);
    }
    out
}

/// The blocks between two "```", with the language of the first line.
fn with_blocks(text: &str, pieces: &mut Vec<String>) -> String {
    const FENCE: &str = "```";
    let (mut out, mut rest) = (String::new(), text);
    while let Some((before, after)) = rest.split_once(FENCE)
        && let Some((inside, next)) = after.split_once(FENCE)
    {
        out.push_str(before);
        let is_language = |line: &str| {
            line.bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        };
        let (language, code) = inside
            .split_once('\n')
            .filter(|(line, _)| is_language(line))
            .unwrap_or(("", inside));
        let language = if language.is_empty() {
            "plaintext"
        } else {
            language
        };
        let block = format!(
            "<pre class=\"{BLOCK}\"><code class=\"language-{language}\">{}</code></pre>",
            escaped(code)
        );
        set_aside(block, &mut out, pieces);
        rest = next;
    }
    out + rest
}

/// What stands between two marks of the same line, from the first one: what is
/// before, inside and after.
fn between<'a>(text: &'a str, mark: &str) -> Option<(&'a str, &'a str, &'a str)> {
    let mut from = 0;
    while let Some(found) = text[from..].find(mark) {
        let opens = from + found;
        let inside = opens + mark.len();
        let line = text[inside..].split('\n').next().unwrap_or_default();
        if let Some(length) = line.find(mark).filter(|length| *length > 0) {
            let closes = inside + length;
            let after = &text[closes + mark.len()..];
            return Some((&text[..opens], &text[inside..closes], after));
        }
        from = inside;
    }
    None
}

fn with_code(text: &str, pieces: &mut Vec<String>) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some((before, code, after)) = between(rest, "`") {
        out.push_str(before);
        let code = format!("<code class=\"{CODE}\">{}</code>", escaped(code));
        set_aside(code, &mut out, pieces);
        rest = after;
    }
    out + rest
}

/// `[words](https://…)`: only addresses of the web are links.
fn with_links(text: &str, pieces: &mut Vec<String>) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(opens) = rest.find('[') {
        let (before, linked) = rest.split_at(opens);
        out.push_str(before);
        let Some((words, address, after)) = link_in(&linked[1..]) else {
            out.push('[');
            rest = &linked[1..];
            continue;
        };
        let opening = format!(
            "<a href=\"{}\" target=\"_blank\" rel=\"noopener noreferrer\" class=\"{LINK}\">",
            escaped(address)
        );
        set_aside(opening, &mut out, pieces);
        out.push_str(words);
        set_aside("</a>".to_string(), &mut out, pieces);
        rest = after;
    }
    out + rest
}

/// The words, the address and what follows a link, its `[` read.
fn link_in(text: &str) -> Option<(&str, &str, &str)> {
    let (words, after) = text.split_once(']')?;
    let (address, after) = after.strip_prefix('(')?.split_once(')')?;
    let host = address
        .strip_prefix("https://")
        .or_else(|| address.strip_prefix("http://"))?;
    // An address holding a piece set aside is code, not an address.
    let is_address = !host.is_empty()
        && !address.contains(|letter: char| letter.is_whitespace() || letter == OPENS);
    let is_link = is_address && !words.is_empty() && !words.contains('\n');
    is_link.then_some((words, address, after))
}

/// The emojis and the mentions, between `<` and `>`.
fn with_tags(
    text: &str,
    name_of: &impl Fn(Mentioned, &str) -> Option<String>,
    pieces: &mut Vec<String>,
) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some(opens) = rest.find('<') {
        let (before, tag) = rest.split_at(opens);
        out.push_str(before);
        let known = tag[1..].split_once('>').and_then(|(inside, after)| {
            let piece = emoji(inside).or_else(|| {
                let (kind, id) = mention_in(inside)?;
                Some(mention(kind, name_of(kind, id)))
            })?;
            Some((piece, after))
        });
        match known {
            Some((piece, after)) => {
                set_aside(piece, &mut out, pieces);
                rest = after;
            }
            None => {
                out.push('<');
                rest = &tag[1..];
            }
        }
    }
    out + rest
}

fn is_number(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit())
}

/// `:name:id`, or `a:name:id` for a moving one.
fn emoji(inside: &str) -> Option<String> {
    let (moves, named) = inside.split_once(':')?;
    let (name, id) = named.split_once(':')?;
    let kind = match moves {
        "" => "png",
        "a" => "gif",
        _ => return None,
    };
    let is_name = !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    (is_name && is_number(id)).then(|| {
        format!(
            "<img class=\"{EMOJI}\" src=\"https://cdn.discordapp.com/emojis/{id}.{kind}?size=48&amp;quality=lossless\" alt=\":{name}:\" title=\":{name}:\" />"
        )
    })
}

fn mention_in(inside: &str) -> Option<(Mentioned, &str)> {
    let (kind, id) = if let Some(id) = inside.strip_prefix("@&") {
        (Mentioned::Role, id)
    } else if let Some(id) = inside.strip_prefix('#') {
        (Mentioned::Channel, id)
    } else {
        let id = inside.strip_prefix('@')?;
        (Mentioned::Member, id.strip_prefix('!').unwrap_or(id))
    };
    is_number(id).then_some((kind, id))
}

fn mention(kind: Mentioned, name: Option<String>) -> String {
    let (sign, unknown) = match kind {
        Mentioned::Member => ('@', "Utilisateur"),
        Mentioned::Role => ('@', "rôle-inconnu"),
        Mentioned::Channel => ('#', "salon-inconnu"),
    };
    let name = escaped(name.as_deref().unwrap_or(unknown));
    format!("<span class=\"{MENTION}\">{sign}{name}</span>")
}

fn styled(text: &str, mark: &str, tag: &str) -> String {
    let (mut out, mut rest) = (String::new(), text);
    while let Some((before, inside, after)) = between(rest, mark) {
        out.push_str(before);
        out.push_str(&format!("<{tag}>{inside}</{tag}>"));
        rest = after;
    }
    out + rest
}

/// A title, a small text or a quotation, each a whole line.
fn line(line: &str) -> String {
    let hashes = line.bytes().take_while(|byte| *byte == b'#').count();
    let written = |after: &str| {
        after
            .strip_prefix(' ')
            .filter(|text| !text.is_empty())
            .map(str::to_string)
    };
    if let 1..=3 = hashes
        && let Some(title) = written(&line[hashes..])
    {
        let size = ["text-lg", "text-base", "text-sm"][hashes - 1];
        return format!(
            "<span class=\"dc-heading dc-h{hashes} block font-bold {size} text-white\">{title}</span>"
        );
    }
    if let Some(small) = line.strip_prefix("-#").and_then(written) {
        return format!("<span class=\"dc-subtext block text-xs text-white/50\">{small}</span>");
    }
    if let Some(quoted) = line.strip_prefix("&gt;").and_then(written) {
        return format!(
            "<span class=\"dc-quote block border-l-4 border-white/20 pl-2\">{quoted}</span>"
        );
    }
    line.to_string()
}
