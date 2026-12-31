//! An article just published, told on Discord in the channel of its category, then to the
//! staff in their notifications.
use runique::{
    aliases::ADb,
    prelude::{serde_json::Value, *},
    translation::Lang,
};

use base_discord::requests::messages::{
    self, Embed, Message,
    components::{Button, Component},
};
use base_settings::SETTINGS;
use base_web::response::Failure;
use base_writing::{
    format::iso_date,
    sent_values::{cut_text, length},
};
use entities_channels::{news_article::Model, news_category_config as category_channel};
use entities_servers::guild;
use entities_team::staff_member;
use guild_core::{
    language,
    network::{data_server, data_server_of},
};
use member_notifications::{
    kinds::NEWS_PUBLISHED,
    sending::{self, Notice, Severity, Ways},
};

const COLOR: u32 = 0x5865f2;

/// How much of the article the announcement shows.
#[derive(Clone, Copy)]
pub(super) enum Length {
    Summary,
    Whole,
}

impl Length {
    pub(super) fn sent(body: &Value) -> Self {
        if body["publishMode"].as_str() == Some("full_embed") {
            Self::Whole
        } else {
            Self::Summary
        }
    }
}

/// Announces the article, already written: what goes wrong is only told to the log.
pub(super) async fn post(engine: &AEngine, guild_id: &str, article: &Model, length: Length) {
    if let Err(failure) = try_to_post(engine, guild_id, article, length).await {
        let why = match failure {
            Failure::Db(error) => ToString::to_string(&error),
            Failure::Discord(error) => ToString::to_string(&error),
            Failure::Refused(_, said) => ToString::to_string(&said),
        };
        tracing::warn!(
            why,
            article = article.id,
            "actualité non annoncée sur Discord"
        );
    }
}

async fn try_to_post(
    engine: &AEngine,
    guild_id: &str,
    article: &Model,
    length: Length,
) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = data_server(db, guild_id).await;
    let Some(channel_id) = channel_for(db, guild_id, &data_id, article).await? else {
        tracing::warn!(guild_id, "aucun salon où annoncer les actualités");
        return Ok(());
    };
    let lang = language::spoken_on(db, guild_id).await;
    let read = Button::link(
        format!("{}/{guild_id}/news", SETTINGS.dashboard_url),
        lang.get("bot.x4_news_read_button"),
    );
    let message = Message::embed(shown(article, length, lang))
        .with_components(vec![Component::buttons(vec![read])]);
    messages::post(&channel_id, &message).await?;
    tell_staff(db, guild_id, article, lang).await?;
    Ok(())
}

/// The channel of its category and subcategory, else of its category alone, else the one
/// of the news, else the public one.
async fn channel_for(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    article: &Model,
) -> Result<Option<String>, DbErr> {
    let (links, usual) = tokio::try_join!(
        search!(category_channel::Entity => GuildId eq data_id).all(db),
        guild::Entity::find_by_id(guild_id)
            .select_only()
            .columns([guild::Column::NewsChannelId, guild::Column::PublicChannelId])
            .into_tuple::<(Option<String>, Option<String>)>()
            .one(db),
    )?;
    let category = article.category.to_lowercase();
    let subcategory = article.subcategory.to_lowercase();
    let of = |subcategory: &str| {
        links.iter().find(|link| {
            link.category.to_lowercase() == category
                && link.subcategory.to_lowercase() == subcategory
        })
    };
    let linked = of(&subcategory).or_else(|| of(""));
    let (news, public) = usual.unwrap_or_default();
    let filled = |id: &String| !id.is_empty();
    Ok(linked
        .map(|link| link.channel_id.clone())
        .filter(filled)
        .or(news.filter(filled))
        .or(public.filter(filled)))
}

fn shown(article: &Model, length: Length, lang: Lang) -> Embed {
    Embed {
        title: format!("📢 {} : {}", article.category, article.title),
        author: Some(messages::Author {
            name: article.author_name.clone(),
            url: None,
        }),
        description: Some(body_of(article, length, lang)),
        color: COLOR,
        footer: Some(lang.get("bot.x4_news_footer").into_owned()),
        image: article.image_url.clone().filter(|url| !url.is_empty()),
        timestamp: iso_date(&article.published_at),
        ..Embed::default()
    }
}

fn body_of(article: &Model, shown: Length, lang: Lang) -> String {
    let summary = article.summary.clone().filter(|text| !text.is_empty());
    match shown {
        Length::Whole => match article.content.trim() {
            "" => summary.unwrap_or_else(|| lang.get("bot.x4_news_no_content").into_owned()),
            content => shortened(content, 3900),
        },
        Length::Summary => summary.unwrap_or_else(|| shortened(&article.content, 200)),
    }
}

/// `text` within `longest`, its last three characters then being dots.
fn shortened(text: &str, longest: usize) -> String {
    if length(text) > longest {
        format!("{}...", cut_text(text, longest - 3))
    } else {
        text.to_string()
    }
}

async fn tell_staff(db: &ADb, guild_id: &str, article: &Model, lang: Lang) -> Result<(), DbErr> {
    let staff_data_id = data_server_of(db, guild_id, staff_member::Entity).await;
    let staff: Vec<String> = search!(staff_member::Entity => GuildId eq staff_data_id)
        .into_select()
        .select_only()
        .column(staff_member::Column::UserId)
        .into_tuple()
        .all(db)
        .await?;
    let title = lang.get("bot.x4_news_staff_title");
    let title = title.replace("{title}", &article.title);
    let message = lang.get("bot.x4_news_staff_message");
    let message = message
        .replace("{category}", &article.category)
        .replace("{author}", &article.author_name);
    let notice = Notice {
        guild_id,
        user_id: "",
        kind: &NEWS_PUBLISHED,
        title: &title,
        message: &message,
        severity: Severity::Info,
        link: Some("/news"),
        actor_id: None,
        data: None,
    };
    let staff = staff.iter().map(String::as_str);
    sending::send_to_each(db, staff, &notice, Ways::default).await;
    Ok(())
}
