//! `/devutils`: reads a token, writes a text in Base64 or back, and hashes one
//! (`apps/bot/src/commands/admin/devutils.ts`).
use base64::{Engine, engine::general_purpose::STANDARD};
use runique::{
    prelude::{
        Sha256,
        serde_json::{self, Value},
    },
    sha2::Digest,
};

use base_discord::{
    requests::messages::{Message, components::Component},
    server_content::emojis::Emojis,
};
use base_security::{crypto::hex, node_base64::bytes_in};
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    language::said,
    screens::panels::{PRIMARY, refusal},
    sending::calls::CommandCall,
};

/// Discord takes 4000 characters in a whole message.
const LONGEST: usize = 1800;

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    let emojis = Emojis::of_discord().await;
    let word = |name: &str| said(call.lang, &format!("x1_devutils_{name}"));
    let content = call.text("content").unwrap_or_default();
    let result = |title: &str, text: &str| {
        let part = format!("{}\n{}", word("result"), in_code("", text));
        shown(&emojis, title, vec![part])
    };
    let answer = match call.path().as_slice() {
        ["jwt"] => {
            let Some((header, payload)) = call.text("token").and_then(parts_of) else {
                let title = word("jwt_invalid_title");
                let refused = refusal(&emojis, &title, &word("jwt_invalid_body"));
                return call.answer_privately(&refused).await;
            };
            let parts = [("Header", header), ("Payload", payload)]
                .map(|(name, json)| format!("**{name}**\n{}", in_code("json", &json)));
            shown(&emojis, &word("jwt_title"), parts.into())
        }
        ["base64"] if call.text("action") == Some("encode") => {
            let title = format!("Base64 {}", word("b64_encoded"));
            result(&title, &STANDARD.encode(content))
        }
        ["base64"] => {
            let title = format!("Base64 {}", word("b64_decoded"));
            result(&title, &String::from_utf8_lossy(&bytes_in(content)))
        }
        ["hash"] => result("SHA-256 Hash", &hex(&Sha256::digest(content))),
        _ => return Ok(()),
    };
    call.answer(&answer).await
}

fn shown(emojis: &Emojis, title: &str, texts: Vec<String>) -> Message {
    let title = format!("### {} {title}", emojis.draw(":info:"));
    let mut parts = vec![Component::text(title), Component::separator(true)];
    parts.extend(texts.into_iter().map(Component::text));
    Message::components(vec![Component::container(Some(PRIMARY), parts)])
}

fn in_code(language: &str, text: &str) -> String {
    format!("```{language}\n{}\n```", cut_text(text, LONGEST))
}

/// The header and the payload of a token, laid out. `None` for what isn't one.
fn parts_of(token: &str) -> Option<(String, String)> {
    let parts: Vec<&str> = token.split('.').collect();
    let [header, payload, _] = parts.as_slice() else {
        return None;
    };
    Some((laid_out(header)?, laid_out(payload)?))
}

/// The JSON `part` holds, one value a line. Its keys stay in the order of the token, that
/// `Value` would lose.
fn laid_out(part: &str) -> Option<String> {
    let json = String::from_utf8_lossy(&bytes_in(part)).into_owned();
    serde_json::from_str::<Value>(&json).ok()?;
    let mut laid_out = String::new();
    let mut depth = 0;
    let mut letters = json.chars().peekable();
    let new_line = |out: &mut String, depth: usize| {
        out.push('\n');
        out.push_str(&"  ".repeat(depth));
    };
    while let Some(letter) = letters.next() {
        match letter {
            '"' => {
                laid_out.push(letter);
                while let Some(inside) = letters.next() {
                    laid_out.push(inside);
                    match inside {
                        '\\' => laid_out.extend(letters.next()),
                        '"' => break,
                        _ => {}
                    }
                }
            }
            '{' | '[' => {
                laid_out.push(letter);
                while letters.next_if(|next| next.is_ascii_whitespace()).is_some() {}
                if let Some(end) = letters.next_if(|next| matches!(next, '}' | ']')) {
                    laid_out.push(end);
                } else {
                    depth += 1;
                    new_line(&mut laid_out, depth);
                }
            }
            '}' | ']' => {
                depth -= 1;
                new_line(&mut laid_out, depth);
                laid_out.push(letter);
            }
            ',' => {
                laid_out.push(letter);
                new_line(&mut laid_out, depth);
            }
            ':' => laid_out.push_str(": "),
            blank if blank.is_ascii_whitespace() => {}
            other => laid_out.push(other),
        }
    }
    Some(laid_out)
}
