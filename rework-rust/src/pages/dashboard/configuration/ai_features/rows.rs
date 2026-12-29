//! The modules and the keys as the page shows them.
use runique::prelude::Serialize;

use guild_ai_features::{
    ListedKey, Overview,
    choices::{KOTBO, MODULES, OFF},
    providers::ANTHROPIC,
};
use tools::writing::translated_texts::{text, text_with};

#[derive(Serialize)]
pub struct Named {
    pub id: &'static str,
    pub name: &'static str,
}

/// How a provider writes its name.
pub fn provider_name(id: &str) -> &'static str {
    match id {
        ANTHROPIC => "Anthropic",
        "openai" => "OpenAI",
        "mistral" => "Mistral",
        "gemini" => "Google Gemini",
        "groq" => "Groq",
        "openrouter" => "OpenRouter",
        _ => "",
    }
}

#[derive(Serialize)]
struct Choice {
    value: String,
    label: String,
    is_chosen: bool,
    /// It lacks a model: it can't be picked yet.
    is_closed: bool,
}

/// A module, and what it may use.
#[derive(Serialize)]
pub struct ModuleRow {
    name: &'static str,
    label: String,
    description: String,
    choices: Vec<Choice>,
}

fn needs_model(key: &ListedKey) -> bool {
    key.provider != ANTHROPIC && key.model.as_deref().is_none_or(str::is_empty)
}

fn label_of(key: &ListedKey) -> String {
    let label = format!("{} ({})", key.label, provider_name(&key.provider));
    if needs_model(key) {
        format!("{label} · {}", text("aif_model_needed"))
    } else {
        label
    }
}

impl ModuleRow {
    pub fn all(overview: &Overview) -> Vec<Self> {
        let rows = MODULES.iter().map(|module| {
            let chosen = overview
                .modules
                .get(module.name)
                .map_or(OFF, String::as_str);
            let choice = |value: &str, label: String, is_closed: bool| Choice {
                is_chosen: value == chosen,
                value: value.to_string(),
                label,
                is_closed,
            };
            let mut choices = vec![choice(OFF, text("aif_choice_off"), false)];
            if overview.kotbo_available || chosen == KOTBO {
                let most = module.kotbo_hourly.to_string();
                let label = text_with("aif_choice_kotbo", &[("max", &most)]);
                choices.push(choice(KOTBO, label, false));
            }
            let own = overview.keys.iter();
            choices.extend(own.map(|key| choice(&key.id, label_of(key), needs_model(key))));
            Self {
                name: module.name,
                label: text(&format!("aif_mod_{}", module.name)),
                description: text(&format!("aif_mod_{}_desc", module.name)),
                choices,
            }
        });
        rows.collect()
    }
}

/// A key of the server.
#[derive(Serialize)]
pub struct KeyRow {
    id: String,
    label: String,
    usage: String,
    /// Kotbo picks the model of the others.
    picks_model: bool,
    model: Option<String>,
    hourly: i32,
    monthly: i32,
    removal: String,
}

impl KeyRow {
    pub fn of(key: ListedKey) -> Self {
        let count = key.used_this_month.to_string();
        let provider = provider_name(&key.provider);
        let title = text_with("aif_remove_title", &[("name", &key.label)]);
        Self {
            usage: text_with(
                "aif_key_usage",
                &[("provider", provider), ("count", &count)],
            ),
            picks_model: key.provider != ANTHROPIC,
            removal: format!("{title}\n\n{}", text("aif_remove_desc")),
            id: key.id,
            label: key.label,
            model: key.model,
            hourly: key.hourly_limit,
            monthly: key.monthly_limit,
        }
    }
}
