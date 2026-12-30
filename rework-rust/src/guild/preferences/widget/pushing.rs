//! Putting the card on the Discord profiles, and taking it off. A profile
//! holds one card only, whatever the number of servers.
use std::collections::HashSet;

use runique::prelude::Serialize;
use runique::{prelude::*, translation::Lang, translation::t};

use super::{card, new_token};
use base_database::{
    data_server::data_server_of,
    db::{create_or_change, now},
};
use base_discord::{
    Refusal,
    member_widgets::{self, WidgetRefusal},
};
use base_redis::shared_with_bot::forget_server_at_once;
use base_settings::SETTINGS;
use base_web::response::Failure;
use entities_settings::widget_subscription::{ActiveModel, Column, Entity};
use entities_team::staff_member;
use guild_core::{
    access::{InGuild, Own},
    language::spoken_on,
};

/// Whether a card is on the profile now, and why not.
#[derive(Serialize)]
pub struct Pushed {
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

impl From<Result<(), String>> for Pushed {
    fn from(pushed: Result<(), String>) -> Self {
        Self {
            ok: pushed.is_ok(),
            error: pushed.err(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PushedAnswer {
    success: bool,
    push_result: Pushed,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ClearedAnswer {
    success: bool,
    clear_result: Pushed,
}

#[derive(Default, Serialize)]
struct AllPushedAnswer {
    success: usize,
    failed: usize,
    failures: Vec<NotPushed>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct NotPushed {
    user_id: String,
    error: String,
}

/// `POST /widget/activate`: the member's own card, on this server.
pub async fn activate(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let (guild_id, user_id) = (&member.guild_id, &member.session.user_id);
    // The token of a card already there stays: its owner gave it to their
    // devices.
    if !turn(&engine.db, guild_id, user_id, true).await? {
        let subscription = ActiveModel {
            guild_id: Set(guild_id.clone()),
            user_id: Set(user_id.clone()),
            enabled: Set(true),
            token: Set(Some(new_token()?)),
            ..Default::default()
        };
        create_or_change(&engine.db, subscription, &[Column::GuildId, Column::UserId]).await?;
    }
    let push_result = Pushed::from(push(&engine.db, guild_id, user_id).await);
    forget_server_at_once(&engine, guild_id).await;
    Ok(Json(PushedAnswer {
        success: push_result.ok,
        push_result,
    })
    .into_response())
}

/// `POST /widget/deactivate`: another server the member keeps a card for takes
/// the place.
pub async fn deactivate(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let (guild_id, user_id) = (&member.guild_id, &member.session.user_id);
    turn(&engine.db, guild_id, user_id, false).await?;
    let clear_result = take_off(&engine.db, user_id).await?.into();
    forget_server_at_once(&engine, guild_id).await;
    Ok(Json(ClearedAnswer {
        success: true,
        clear_result,
    })
    .into_response())
}

/// `POST /widget/refresh`
pub async fn refresh(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let pushed = push(&engine.db, &member.guild_id, &member.session.user_id).await;
    Ok(Json(PushedAnswer {
        success: true,
        push_result: pushed.into(),
    })
    .into_response())
}

/// `POST /widget/refresh-all`: one after the other, Discord limits how many
/// profiles are written at once. One that fails doesn't stop the others.
pub async fn refresh_all(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    let data_id = data_server_of(db, guild_id, staff_member::Entity).await;
    let staff = search!(staff_member::Entity => GuildId eq data_id.as_str())
        .into_select()
        .select_only()
        .column(staff_member::Column::UserId)
        .into_tuple::<String>();
    let subscribed = search!(Entity => GuildId eq guild_id, Enabled eq true)
        .into_select()
        .select_only()
        .column(Column::UserId)
        .into_tuple::<String>();
    let (staff, subscribed) = tokio::try_join!(staff.all(db), subscribed.all(db))?;
    let subscribed: HashSet<String> = subscribed.into_iter().collect();

    let mut answer = AllPushedAnswer::default();
    for user_id in staff {
        if !subscribed.contains(&user_id) {
            continue;
        }
        match push(db, guild_id, &user_id).await {
            Ok(()) => answer.success += 1,
            Err(error) => {
                answer.failed += 1;
                answer.failures.push(NotPushed { user_id, error });
            }
        }
    }
    tracing::info!(
        guild_id,
        done = answer.success,
        failed = answer.failed,
        "widgets du staff rafraîchis"
    );
    Ok(Json(answer).into_response())
}

/// Turns the subscription on or off; `false` when there is none.
async fn turn(db: &ADb, guild_id: &str, user_id: &str, on: bool) -> Result<bool, DbErr> {
    let turned = Entity::update_many()
        .set(ActiveModel {
            enabled: Set(on),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::UserId.eq(user_id))
        .exec(db)
        .await?;
    Ok(turned.rows_affected > 0)
}

/// Puts the card of the server on the profile; the error is what to tell the
/// member.
pub async fn push(db: &ADb, guild_id: &str, user_id: &str) -> Result<(), String> {
    let lang = spoken_on(db, guild_id).await;
    if SETTINGS.discord_client_id.is_empty() {
        return Err(lang.get("bot.y4_widgetService_env_missing").to_string());
    }
    let card = match card::of_member(db, guild_id, user_id, lang).await {
        Ok(Some(card)) => card,
        Ok(None) => return Err(lang.get("bot.y4_widgetService_staff_missing").to_string()),
        Err(error) => {
            tracing::error!(%error, guild_id, user_id, "widget non préparé");
            return Err(t("api.internal").to_string());
        }
    };
    let refusal = match member_widgets::write(user_id, &card).await {
        Ok(()) => return Ok(()),
        Err(refusal) => refusal,
    };
    // Someone who took their permission back is refused at every refresh.
    if !matches!(refusal, WidgetRefusal::NotAuthorized) {
        tracing::warn!(?refusal, guild_id, user_id, "widget refusé par Discord");
    }
    Err(why_not_written(&refusal, lang))
}

fn why_not_written(refusal: &WidgetRefusal, lang: Lang) -> String {
    let key = match refusal {
        WidgetRefusal::NotAuthorized => "bot.y4_widgetService_reauthorize",
        WidgetRefusal::IdentityTaken => "bot.y4_widgetService_identity_taken",
        WidgetRefusal::OtherIdentity => "bot.y4_widgetService_identity_mismatch",
        WidgetRefusal::NotLinked => "bot.y4_widgetService_no_identity",
        WidgetRefusal::Other(refusal) => return said_by_discord(refusal),
    };
    lang.get(key).to_string()
}

fn said_by_discord(refusal: &Refusal) -> String {
    format!("Discord API: {}", refusal.in_full())
}

/// Takes the card off the profile, or puts the one of another server where the
/// member still wants it.
pub async fn take_off(db: &ADb, user_id: &str) -> Result<Result<(), String>, DbErr> {
    let elsewhere = search!(Entity => UserId eq user_id, Enabled eq true, desc UpdatedAt)
        .into_select()
        .select_only()
        .column(Column::GuildId)
        .into_tuple::<String>()
        .one(db)
        .await?;
    if let Some(guild_id) = elsewhere
        && push(db, &guild_id, user_id).await.is_ok()
    {
        return Ok(Ok(()));
    }
    Ok(member_widgets::clear(user_id).await.map_err(|refusal| {
        tracing::error!(?refusal, user_id, "widget non retiré");
        said_by_discord(&refusal)
    }))
}
