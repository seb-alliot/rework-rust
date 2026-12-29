//! `POST /clans/reset-all`: the clans, their points, their bets and their debts go
//! away, back to the first season. The members keep their roles.
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use runique::{
    prelude::{serde_json::json, *},
    utils::aliases::ADb,
};

use crate::{enter, record_write};
use base_database::db::now;
use base_discord::server_content::{
    channels::rename,
    server::{kind::CATEGORY, read_again},
};
use base_scheduling::background::run_in_background;
use base_web::response::Failure;
use entities_community_life::{
    clan, clan_debt_snapshot as kept_debt, clan_member_contribution as contribution,
    clan_point_debt as debt,
};
use entities_games::{clan_bet as bet, clan_bet_season_award as award};
use entities_servers::guild;
use guild_core::{access::Own, language::spoken_on};

/// How the mark of the champions starts in the name of a category: `QG [🏆 …]`.
const TROPHY: &str = "[🏆";

/// `name` without the mark of the champions, nor two spaces in a row.
fn without_trophy(name: &str) -> String {
    let mut left = String::new();
    let mut rest = name;
    while let Some(start) = rest.find(TROPHY) {
        let Some(end) = rest[start..].find(']') else {
            break;
        };
        left.push_str(&rest[..start]);
        left.push(' ');
        rest = &rest[start + end + 1..];
    }
    left.push_str(rest);
    left.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Takes the mark off the categories of the clans, before they are forgotten.
async fn clean_categories(
    db: &ADb,
    guild_id: &str,
    channel_ids: &[String],
) -> Result<(), base_discord::DiscordError> {
    let server = read_again(guild_id).await?;
    let Some(server) = server.as_ref() else {
        return Ok(());
    };
    let lang = spoken_on(db, guild_id).await;
    let reason = lang.get("bot.x3_clan_reset_reason");
    let mut seen = HashSet::new();
    for channel_id in channel_ids {
        let category = server
            .channel(channel_id)
            .and_then(|channel| server.channel(channel.parent_id()?))
            .filter(|category| category.kind == CATEGORY);
        let Some(category) = category.filter(|category| seen.insert(&category.id)) else {
            continue;
        };
        if !category.name.contains(TROPHY) {
            continue;
        }
        let name = without_trophy(&category.name);
        if let Err(error) = rename(&category.id, &name, &reason).await {
            let category_id = &category.id;
            tracing::warn!(%error, guild_id, category_id, "catégorie de clan non renommée");
        }
    }
    Ok(())
}

async fn forget_everything(
    transaction: &DatabaseTransaction,
    guild_id: &str,
    data_id: &str,
) -> Result<(), DbErr> {
    contribution::Entity::delete_many()
        .filter(contribution::Column::GuildId.eq(data_id))
        .exec(transaction)
        .await?;
    clan::Entity::delete_many()
        .filter(clan::Column::GuildId.eq(data_id))
        .exec(transaction)
        .await?;
    bet::Entity::delete_many()
        .filter(bet::Column::GuildId.eq(data_id))
        .exec(transaction)
        .await?;
    debt::Entity::delete_many()
        .filter(debt::Column::GuildId.eq(data_id))
        .exec(transaction)
        .await?;
    // Kept, they would bring back debts to clans that are gone.
    kept_debt::Entity::delete_many()
        .filter(kept_debt::Column::GuildId.eq(data_id))
        .exec(transaction)
        .await?;
    // The first season comes again, and has its podium.
    award::Entity::delete_many()
        .filter(award::Column::GuildId.eq(data_id))
        .exec(transaction)
        .await?;
    guild::Entity::update_many()
        .set(guild::ActiveModel {
            current_clan_season: Set(1),
            last_winning_clan_id: Set(None),
            clan_season_starts_at: Set(None),
            clan_season_ends_at: Set(None),
            clans_enabled: Set(false),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(guild::Column::Id.eq(guild_id))
        .exec(transaction)
        .await?;
    Ok(())
}

/// `POST /clans/reset-all`.
pub async fn reset_all(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let guild_id = member.guild_id.clone();
    let data_id = enter(&engine.db, &member, |rights| rights.can_configure).await?;
    let channel_ids: Vec<Option<String>> =
        search!(clan::Entity => GuildId eq data_id.as_str(), GeneralChannelId not_null)
            .into_select()
            .select_only()
            .column(clan::Column::GeneralChannelId)
            .into_tuple()
            .all(&engine.db)
            .await?;
    let transaction = engine.db.begin().await?;
    forget_everything(&transaction, &guild_id, &data_id).await?;
    transaction.commit().await?;

    let db = engine.db.clone();
    let channel_ids: Vec<String> = channel_ids.into_iter().flatten().collect();
    run_in_background("nettoyage des catégories de clan", async move {
        clean_categories(&db, &guild_id, &channel_ids).await
    });
    let details = "Réinitialisation totale des clans, contributions et retour à la saison 1. \
                   Balises de champion retirées des QG.";
    let action = "Réinitialisation Totale des Clans";
    record_write(&engine, &member, action, details).await;
    Ok(Json(json!({ "success": true })).into_response())
}
