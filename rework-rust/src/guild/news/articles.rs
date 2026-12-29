//! `POST /news`, `PATCH` and `DELETE /news/{article_id}`: an article written, changed or
//! removed. Published, it is announced on Discord (`announcement`).
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use runique::sea_orm::IntoActiveModel;

use super::{
    announcement::{self, Length},
    article_as_json,
    changes::{self, enter, note},
};
use base_database::db::{now, set_if_sent};
use base_discord::server_content::server;
use base_discord_people::{identities, present_members::usual_picture};
use base_web::{request::JsonBody, response::Failure};
use entities_channels::news_article as article;
use guild_core::access::{InGuild, Own};

const USUAL_CATEGORY: &str = "Mise à jour";
/// The picture of who wrote it, in pixels.
const PICTURE: u16 = 256;

#[derive(Deserialize)]
pub struct ArticleInPath {
    pub article_id: String,
}

fn bad_request(key: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(key))
}

pub(super) fn not_found() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.news_article_not_found"))
}

/// What is sent under `name`; `None` for an empty text, as for none.
fn filled<'a>(sent: &'a Value, name: &str) -> Option<&'a str> {
    sent[name].as_str().filter(|text| !text.is_empty())
}

/// The name and the picture of who writes, as Discord knows them now.
async fn author(member: &InGuild) -> (String, Option<String>) {
    let session = &member.session;
    let known = match server::ask_user(&session.user_id).await {
        Ok(known) => known,
        Err(error) => {
            tracing::warn!(%error, "auteur de l'actualité non lu sur Discord");
            None
        }
    };
    let Some(user) = known else {
        return (session.username.clone(), None);
    };
    let picture = identities::account_avatar(&user, PICTURE);
    let picture = picture.unwrap_or_else(|| usual_picture(&user.id));
    let name = user.global_name.filter(|name| !name.is_empty());
    (name.unwrap_or(user.username), Some(picture))
}

/// `POST /news`
pub async fn create(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let (Some(title), Some(content)) = (filled(&sent, "title"), filled(&sent, "content")) else {
        return Err(bad_request("api.news_article_incomplete"));
    };
    let (author_name, author_avatar) = author(&member).await;
    let is_published = sent["published"].as_bool().unwrap_or(false);
    let category = filled(&sent, "category").unwrap_or(USUAL_CATEGORY);
    let optional = |name: &str| Set(filled(&sent, name).map(str::to_string));
    let article = article::ActiveModel {
        guild_id: Set(data_id),
        title: Set(title.to_string()),
        content: Set(content.to_string()),
        summary: optional("summary"),
        image_url: optional("imageUrl"),
        category: Set(category.to_string()),
        subcategory: Set(filled(&sent, "subcategory").unwrap_or_default().to_string()),
        published: Set(is_published),
        author_id: Set(member.session.user_id.clone()),
        author_name: Set(author_name),
        author_avatar: Set(author_avatar),
        published_at: Set(now()),
        ..Default::default()
    }
    .insert(db)
    .await?;

    let action = if is_published {
        "Publication actualité"
    } else {
        "Création brouillon actualité"
    };
    let details = format!("Article \"{title}\" de catégorie \"{category}\" créé.");
    note(&engine, &member, action, &details).await;
    if is_published {
        announcement::post(&engine, &member.guild_id, &article, Length::sent(&sent)).await;
    }
    Ok((StatusCode::CREATED, Json(article_as_json(&article))).into_response())
}

/// `PATCH /news/{article_id}`: only what is sent changes. Published by this change, the
/// article is announced and dated from now.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ArticleInPath { article_id }): Path<ArticleInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let before = search!(article::Entity => Id eq article_id, GuildId eq data_id)
        .first(db)
        .await?
        .ok_or_else(not_found)?;
    if !sent.is_object() {
        return Err(bad_request("api.data_missing"));
    }
    let text = |sent: &Value| {
        let text = sent.as_str().map(str::to_string);
        text.ok_or_else(|| bad_request("api.payload_invalid"))
    };
    let optional = |sent: &Value| match sent {
        Value::Null => Ok(None),
        sent => text(sent).map(Some),
    };
    let is_published = sent["published"].as_bool();
    let becomes_published = is_published == Some(true) && !before.published;
    let mut row = article::ActiveModel {
        title: set_if_sent(&sent, "title", text)?,
        content: set_if_sent(&sent, "content", text)?,
        summary: set_if_sent(&sent, "summary", optional)?,
        image_url: set_if_sent(&sent, "imageUrl", optional)?,
        category: set_if_sent(&sent, "category", text)?,
        subcategory: set_if_sent(&sent, "subcategory", text)?,
        updated_at: Set(now()),
        ..before.into_active_model()
    };
    if let Some(is_published) = is_published {
        row.published = Set(is_published);
    }
    if becomes_published {
        row.published_at = Set(now());
    }
    let article = row.update(db).await?;

    let action = if becomes_published {
        "Publication actualité"
    } else {
        "Modification actualité"
    };
    let details = format!(
        "Article \"{}\" mis à jour (Publié: {}).",
        article.title, article.published
    );
    note(&engine, &member, action, &details).await;
    if becomes_published {
        announcement::post(&engine, &member.guild_id, &article, Length::sent(&sent)).await;
    }
    Ok(Json(article_as_json(&article)).into_response())
}

/// `DELETE /news/{article_id}`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ArticleInPath { article_id }): Path<ArticleInPath>,
) -> Result<Response, Failure> {
    changes::remove_article(&engine, &member, &article_id).await?;
    Ok(Json(json!({ "success": true })).into_response())
}
