//! What an application says of who sent it, and whether the rules of the server refuse it
//! at once.
// Bot: recruitmentService.ts, `createCandidature` and `checkAutoReject`.
use runique::prelude::serde_json::{Map, Value};
use runique::translation::Lang;

use crate::auto_refusal::AutoRefusal;
use base_writing::format::{is_discord_id, without_accents};

pub type Answers = Map<String, Value>;

/// Open questions whose answer may be short.
const MAY_BE_SHORT: [&str; 3] = [
    "experience de moderation",
    "role que vous occupiez",
    "responsabilites principales",
];
/// What the questions with a short answer are about.
const SHORT: [&str; 21] = [
    "âge",
    "age",
    "ans",
    "micro",
    "discord",
    "pseudo",
    "username",
    "identifiant",
    "nom d'utilisateur",
    "mail",
    "prénom",
    "prenom",
    "nom",
    "horodateur",
    "timestamp",
    "disponibilité",
    "disponibilite",
    "combien de temps",
    "heures par",
    "fuseau",
    "timezone",
];
const OLDEST: i64 = 120;

fn holds_one_of(question: &str, words: &[&str]) -> bool {
    words.iter().any(|word| question.contains(word))
}

/// An answer as a text; those of a question with several are joined by `between`.
fn written(answer: &Value, between: &str) -> String {
    match answer {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Array(several) => {
            let several: Vec<String> = several.iter().map(|one| written(one, between)).collect();
            several.join(between)
        }
        other => other.to_string(),
    }
}

/// Who sent the application, as far as its answers tell.
#[derive(Default)]
pub struct Candidate {
    pub discord_id: Option<String>,
    pub username: Option<String>,
    pub email: Option<String>,
}

impl Candidate {
    pub fn read(answers: &Answers) -> Self {
        let mut found = Self::default();
        let mut pseudonym = None;
        for (question, answer) in answers {
            let question = question.to_lowercase();
            let answer = written(answer, ",").trim().to_string();
            if answer.is_empty() {
                continue;
            }
            let names_account = ["nom", "utilisateur", "id"];
            if question.contains("discord") && holds_one_of(&question, &names_account) {
                if is_discord_id(&answer) {
                    found.discord_id = Some(answer.clone());
                } else {
                    found.username = Some(answer.clone());
                }
            }
            if question.contains("mail") {
                found.email.get_or_insert(answer);
            } else if holds_one_of(&question, &["pseudo", "username"]) {
                pseudonym.get_or_insert(answer);
            }
        }
        found.username = found.username.or(pseudonym);
        found
    }
}

/// The age given, when it is one.
fn age(answers: &Answers) -> Option<i64> {
    let about_age = |question: &str| holds_one_of(&question.to_lowercase(), &["âge", "age", "ans"]);
    answers
        .iter()
        .filter(|(question, _)| about_age(question))
        .find_map(|(_, answer)| {
            let answer = written(answer, ",");
            let digits: String = answer
                .trim()
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            let age: i64 = digits.parse().ok()?;
            (1..OLDEST).contains(&age).then_some(age)
        })
}

fn has_no_microphone(answers: &Answers) -> bool {
    let about_it = answers
        .iter()
        .filter(|(question, _)| question.to_lowercase().contains("micro"));
    let mut said = about_it.filter_map(|(_, answer)| {
        let first = match answer {
            Value::Array(several) => several.first()?,
            one => one,
        };
        match written(first, ",").to_lowercase().trim() {
            "oui" | "yes" | "true" | "1" => Some(true),
            "non" | "no" | "false" | "0" => Some(false),
            _ => None,
        }
    });
    said.next() == Some(false)
}

/// Why the rules of the server refuse the application, told in `lang`.
pub fn refusal(answers: &Answers, rules: AutoRefusal, lang: Lang) -> Option<String> {
    if !rules.enabled {
        return None;
    }
    let least = i64::from(rules.min_age);
    if let Some(age) = age(answers).filter(|age| *age < least) {
        let why = lang.get("bot.recruit_auto_reject_age");
        let why = why.replace("{age}", &age.to_string());
        return Some(why.replace("{min}", &least.to_string()));
    }
    if rules.require_mic && has_no_microphone(answers) {
        return Some(lang.get("bot.recruit_auto_reject_mic").into_owned());
    }
    let shortest = usize::try_from(rules.min_length).unwrap_or(0);
    let is_open = |question: &str| {
        !holds_one_of(&without_accents(question), &MAY_BE_SHORT)
            && !holds_one_of(&question.to_lowercase(), &SHORT)
    };
    answers
        .iter()
        .filter(|(question, _)| is_open(question))
        .find_map(|(question, answer)| {
            let length = written(answer, ", ").encode_utf16().count();
            (length < shortest).then(|| {
                let why = lang.get("bot.recruit_auto_reject_length");
                why.replace("{length}", &length.to_string())
                    .replace("{min}", &shortest.to_string())
                    .replace("{field}", question)
            })
        })
}
