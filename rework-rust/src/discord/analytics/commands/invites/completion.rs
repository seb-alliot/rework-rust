//! What completes the options of `/invites create`, in the language of who types.
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::{CommandCall, SuggestedNumber, Suggestion},
};

/// Discord takes no longer one.
const LONGEST: usize = 100;

pub async fn complete(call: &CommandCall) -> Result<(), Failed> {
    match call.typed() {
        Some(("expires", typed)) => call.suggest(&durations(call, typed.trim())).await,
        Some(("max_uses", _)) => call.suggest_numbers(&uses(call)).await,
        _ => call.suggest(&[]).await,
    }
}

/// The usual ones, after what is `typed`: any duration is taken.
fn durations(call: &CommandCall, typed: &str) -> Vec<Suggestion> {
    let lang = call.own_lang();
    let counted = |value: &str, unit: &str, number: &str| Suggestion {
        name: said_with(lang, &format!("inv_ac_{unit}"), &[("n", number)]),
        value: value.to_string(),
    };
    let mut suggestions = vec![
        counted("30m", "minutes", "30"),
        counted("1h", "hours", "1"),
        counted("6h", "hours", "6"),
        counted("12h", "hours", "12"),
        counted("1d", "days", "1"),
        counted("7d", "days", "7"),
        Suggestion {
            name: said(lang, "inv_ac_never"),
            value: "never".to_string(),
        },
    ];
    let is_usual = suggestions.iter().any(|usual| usual.value == typed);
    if !typed.is_empty() && !is_usual {
        let typed = cut_text(typed, LONGEST).to_string();
        suggestions.insert(
            0,
            Suggestion {
                name: typed.clone(),
                value: typed,
            },
        );
    }
    suggestions
}

fn uses(call: &CommandCall) -> Vec<SuggestedNumber> {
    let lang = call.own_lang();
    let suggestions = [0, 1, 5, 10, 25, 50, 100].map(|value: i64| SuggestedNumber {
        name: match value {
            0 => said(lang, "inv_ac_unlimited"),
            uses => said_with(lang, "inv_ac_uses", &[("n", &uses.to_string())]),
        },
        value,
    });
    suggestions.into()
}
