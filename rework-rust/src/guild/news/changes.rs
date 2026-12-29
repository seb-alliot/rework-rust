//! An article removed, and the channel each category is announced in:
//! `POST /news/category-configs` and `DELETE /news/category-configs/{link_id}`.
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
    utils::aliases::ADb,
};

use super::{NEWS, articles, shown_category_channel};
use base_database::db::{create_or_change, now};
use base_discord::{DiscordError, server_content::server};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::text;
use entities_channels::{news_article as article, news_category_config as category_channel};
use guild_core::{
    access::{InGuild, Own},
    features::sections::Sections,
    journal,
    network::data_server,
};

/// Refuses a server where the module is off, and who may not moderate. Gives the
/// server whose data this one uses.
pub(super) async fn enter(db: &ADb, member: &InGuild) -> Result<String, Failure> {
    Sections::of(db, member, NEWS).await?;
    if !member.access.can_moderate() {
        let why = t("api.news_moderators_only");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    Ok(data_server(db, &member.guild_id).await)
}

fn not_found(why: &str) -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t(why))
}

pub(super) async fn note(engine: &AEngine, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: "Actualités",
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(&engine.db, member, entry).await;
}

pub async fn remove_article(engine: &AEngine, member: &InGuild, id: &str) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = enter(db, member).await?;
    let removed = article::Entity::delete_many()
        .filter(article::Column::Id.eq(id))
        .filter(article::Column::GuildId.eq(data_id))
        .exec_with_returning(db)
        .await?;
    let Some(article) = removed.first() else {
        return Err(articles::not_found());
    };
    let details = format!("Article \"{}\" supprimé.", article.title);
    note(engine, member, "Suppression actualité", &details).await;
    Ok(())
}

/// Has the articles of a category announced in a channel; one channel by category and
/// subcategory, the last picked.
pub async fn link_category(
    engine: &AEngine,
    member: &InGuild,
    category: &str,
    subcategory: &str,
    channel_id: &str,
) -> Result<category_channel::Model, Failure> {
    let db = &engine.db;
    let data_id = enter(db, member).await?;
    if category.is_empty() || channel_id.is_empty() {
        let why = t("api.news_link_incomplete");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let Some(channel) = channel_name(&member.guild_id, channel_id).await? else {
        let why = t("api.news_channel_unreachable");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    };
    let row = category_channel::ActiveModel {
        guild_id: Set(data_id),
        category: Set(category.to_string()),
        subcategory: Set(subcategory.to_string()),
        channel_id: Set(channel_id.to_string()),
        updated_at: Set(now()),
        ..<category_channel::ActiveModel as Default>::default()
    };
    let key = [
        category_channel::Column::GuildId,
        category_channel::Column::Category,
        category_channel::Column::Subcategory,
    ];
    let link = create_or_change(db, row, &key).await?;
    let details = format!(
        "Configuration du salon #{channel} pour la catégorie \"{category}\"{}.",
        subcategory_key(subcategory)
    );
    note(engine, member, "Config catégorie actualité", &details).await;
    Ok(link)
}

pub async fn unlink_category(engine: &AEngine, member: &InGuild, id: &str) -> Result<(), Failure> {
    let db = &engine.db;
    let data_id = enter(db, member).await?;
    let removed = category_channel::Entity::delete_many()
        .filter(category_channel::Column::Id.eq(id))
        .filter(category_channel::Column::GuildId.eq(data_id))
        .exec_with_returning(db)
        .await?;
    let Some(link) = removed.first() else {
        return Err(not_found("api.news_link_not_found"));
    };
    let details = format!(
        "Configuration de catégorie \"{}\"{} supprimée.",
        link.category,
        subcategory_key(&link.subcategory)
    );
    let action = "Suppression config catégorie actualité";
    note(engine, member, action, &details).await;
    Ok(())
}

/// `POST /news/category-configs`: `{ category, subcategory, channelId }`.
pub async fn save_link(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let [category, subcategory, channel_id] =
        ["category", "subcategory", "channelId"].map(|name| text(sent.get(name)));
    let link = link_category(&engine, &member, category, subcategory, channel_id).await?;
    Ok(Json(shown_category_channel(&link)).into_response())
}

#[derive(Deserialize)]
pub struct LinkInPath {
    link_id: String,
}

/// `DELETE /news/category-configs/{link_id}`
pub async fn remove_link(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(LinkInPath { link_id }): Path<LinkInPath>,
) -> Result<Response, Failure> {
    unlink_category(&engine, &member, &link_id).await?;
    Ok(Json(json!({ "success": true })).into_response())
}

fn subcategory_key(subcategory: &str) -> String {
    if subcategory.is_empty() {
        String::new()
    } else {
        format!(" ({subcategory})")
    }
}

/// The name of a channel of the server. One just created isn't in the kept answer yet:
/// Discord is asked again.
async fn channel_name(guild_id: &str, id: &str) -> Result<Option<String>, DiscordError> {
    let kept = server::server(guild_id).await?;
    let name = |server: &server::Server| server.channel(id).map(|channel| channel.name.clone());
    if let Some(name) = (*kept).as_ref().and_then(name) {
        return Ok(Some(name));
    }
    let fresh = server::ask_server(guild_id).await?;
    Ok(fresh.as_ref().and_then(name))
}
