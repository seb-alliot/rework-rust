//! Rules ready to be published, that the member writes again rather than from nothing.
use runique::prelude::*;

use crate::{
    PATH,
    presets::{articles::articles, panel_colors::USUAL_COLOR},
    screen_frame::Frame,
    server_content::server_name,
    server_language::ServerLanguage,
};
use base_web::response::Failure;
use base_writing::format::without_accents;
use dashboard_frame::visit::member_visit::Visit;
use forms_server_settings::ChosenRules;
use guild_core::network::data_server;
use guild_moderation::regulation;
use tools::{
    discord::discord_text::{Piece, pieces},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, filled, text, text_with},
    },
};

const TEMPLATE: &str = "pages/dashboard/onboarding/steps/rules.html";

const TEXTS: &[&str] = &[
    "obx_continue",
    "obx_ru_edit",
    "obx_ru_empty",
    "obx_ru_title",
    "obx_skip",
    "obx_st_present",
    "onb_rules_publishing",
    "onb_rules_text_aria",
    "onb_rules_title_aria",
];

/// What `steps/rules.js` says.
const SAID: &[&str] = &[
    "obx_continue",
    "obx_ru_done",
    "obx_ru_edit",
    "onb_rules_add_aria",
    "onb_rules_add_count",
    "onb_rules_publish",
    "onb_rules_publish_count",
    "onb_rules_remove_aria",
    "onb_rules_save_failed",
];

#[derive(Serialize)]
struct RulesScreen {
    address: String,
    form: &'static str,
    frame: Frame,
    lead: String,
    /// Those the server has already: they stay.
    kept: Vec<KeptArticle>,
    offered: Vec<OfferedArticle>,
    panel: Panel,
    usual_color: &'static str,
    said: &'static Texts,
    text: &'static Texts,
}

#[derive(Serialize)]
struct KeptArticle {
    emoji: Vec<Piece>,
    title: String,
    /// As the preview shows it.
    field: Field,
}

#[derive(Serialize)]
struct Field {
    name: String,
    value: String,
}

#[derive(Serialize)]
struct OfferedArticle {
    name: &'static str,
    emoji: &'static str,
    title: String,
    description: String,
    is_ticked: bool,
}

/// What is around the articles on Discord, in the language of the server.
#[derive(Serialize)]
struct Panel {
    channel: String,
    title: String,
    description: String,
}

pub async fn show_rules(engine: &AEngine, visit: Visit) -> Result<Response, Failure> {
    let id = visit.guild_id();
    let (language, server, kept) = tokio::join!(
        ServerLanguage::of(&visit),
        server_name(id),
        kept_articles(engine, id),
    );
    let taken: Vec<String> = kept.iter().map(|one| plain(&one.title)).collect();
    let server = server.unwrap_or_else(|| language.text("bot_rules_embed_your_server"));
    let screen = RulesScreen {
        address: link_to(id, PATH),
        form: ChosenRules::NAME,
        frame: Frame::of("rules"),
        lead: if kept.is_empty() {
            text("obx_ru_lead")
        } else {
            let count = kept.len().to_string();
            text_with("obx_ru_lead_existing", &[("count", &count)])
        },
        kept,
        offered: articles(language)
            .into_iter()
            .map(|article| OfferedArticle {
                name: article.name,
                emoji: article.emoji,
                is_ticked: article.is_usual && !taken.contains(&plain(&article.title)),
                title: article.title,
                description: article.description,
            })
            .collect(),
        panel: Panel {
            channel: language.text("bot_ch_rules"),
            title: filled(language.text("bot_rules_embed_title"), "server", &server),
            description: language.text("bot_rules_embed_desc"),
        },
        usual_color: USUAL_COLOR,
        said: kept_texts(SAID),
        text: kept_texts(TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "screen", &screen).await)
}

/// Those published, none when they can't be read: the member then unticks what is there.
async fn kept_articles(engine: &AEngine, guild_id: &str) -> Vec<KeptArticle> {
    let data_id = data_server(&engine.db, guild_id).await;
    match regulation::articles(&engine.db, &data_id).await {
        Ok(articles) => articles
            .into_iter()
            .filter(|article| article.enabled)
            .map(|article| {
                let emoji = article.emoji.unwrap_or_default();
                KeptArticle {
                    emoji: pieces(&emoji),
                    field: Field {
                        name: format!("{emoji} {}", article.title).trim().to_owned(),
                        value: article.description,
                    },
                    title: article.title,
                }
            })
            .collect(),
        Err(error) => {
            tracing::warn!(%error, "règlement illisible");
            Vec::new()
        }
    }
}

/// Two titles are the same when they say the same without accents nor punctuation.
fn plain(title: &str) -> String {
    let title = without_accents(&title.to_lowercase());
    title.chars().filter(char::is_ascii_alphanumeric).collect()
}
