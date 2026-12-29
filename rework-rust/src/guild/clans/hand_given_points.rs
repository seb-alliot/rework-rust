//! `POST /clans/points`: points the staff gives to a clan or a member, or takes
//! back from them.
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::{t, tf},
    utils::aliases::ADb,
};

use super::{enter, record_write, seasons::SeasonState};
use base_database::{db::now, whole_row::whole_row};
use base_discord::server_content::server::{Member, ask_member, server};
use base_discord_people::{identities::avatar_of, present_members::usual_picture};
use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::{created_at_of_id, grouped_number},
    sent_values::{date_in, text},
};
use entities_community_life::clan_member_contribution as contribution;
use entities_servers::member_profile as profile;
use guild_core::access::Own;
use guild_progression::clans::{
    WHOLE_CLAN,
    contributions::{
        Credited, Line, Points, credit_in, relay, source::ADMIN, tell_credited, write_line,
    },
    main_account,
    member_points::clan_among,
    of_server,
};

/// More is a typing mistake.
const MOST: f64 = 1_000_000.0;
/// The size of the pictures `member_profiles` keeps, in pixels.
const PICTURE: u16 = 256;

fn bad_request(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

/// A whole number other than zero, negative to take points back.
fn amount_in(sent: &Value) -> Result<i64, Failure> {
    let amount = sent.get("amount").and_then(Value::as_f64);
    let amount = amount.ok_or_else(|| bad_request(&t("api.clan_points_amount_missing")))?;
    if amount.fract() != 0.0 || amount == 0.0 {
        return Err(bad_request(&t("api.clan_points_amount_not_whole")));
    }
    if amount.abs() > MOST {
        let most = grouped_number(MOST as i64, current_lang().code());
        return Err(bad_request(&tf(
            "api.clan_points_amount_too_large",
            &[most],
        )));
    }
    Ok(amount as i64)
}

/// Who the points go to, or are taken from.
struct Holder {
    clan_id: String,
    clan_name: String,
    /// The main account of the member, or [`WHOLE_CLAN`].
    account: String,
}

impl Holder {
    fn is_whole_clan(&self) -> bool {
        self.account == WHOLE_CLAN
    }
}

/// Someone who never did anything here has no profile yet: their name is written
/// now that Discord gives it.
async fn write_profile(db: &ADb, guild_id: &str, data_id: &str, member: &Member) {
    let picture =
        avatar_of(guild_id, member, PICTURE).unwrap_or_else(|| usual_picture(member.id()));
    let row = profile::ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        guild_id: Set(data_id.to_string()),
        user_id: Set(member.id().to_string()),
        user_tag: Set(Some(member.user.tag())),
        username: Set(Some(member.user.username.clone())),
        global_name: Set(member.user.global_name.clone()),
        display_name: Set(Some(member.shown_name().to_string())),
        avatar_url: Set(Some(picture)),
        is_bot: Set(member.user.bot),
        account_created_at: Set(created_at_of_id(member.id())),
        guild_joined_at: Set(member.joined_at.as_deref().and_then(date_in)),
        last_seen_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    };
    let written = profile::Entity::insert_many([row])
        .on_conflict_do_nothing_on([profile::Column::GuildId, profile::Column::UserId])
        .exec_without_returning(db)
        .await;
    if let Err(error) = written {
        tracing::warn!(%error, guild_id, "profil du membre non créé");
    }
}

/// The member `user_id`, in the clan their role says.
async fn member_holder(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    user_id: &str,
) -> Result<Holder, Failure> {
    let is_reachable = server(guild_id).await.is_ok_and(|server| server.is_some());
    if !is_reachable {
        let why = t("api.clan_points_no_discord");
        return Err(Failure::refused(StatusCode::INTERNAL_SERVER_ERROR, &why));
    }
    let member = ask_member(guild_id, user_id).await.ok().flatten();
    let member = member.ok_or_else(|| {
        let why = t("api.clan_points_member_gone");
        Failure::refused(StatusCode::NOT_FOUND, &why)
    })?;
    write_profile(db, guild_id, data_id, &member).await;
    let clans = of_server(db, data_id).await?;
    let clan = clan_among(&clans, &member);
    let clan = clan.ok_or_else(|| bad_request(&t("api.clan_points_member_without_clan")))?;
    Ok(Holder {
        clan_id: clan.id.clone(),
        clan_name: clan.name.clone(),
        account: main_account(db, data_id, user_id).await?,
    })
}

async fn clan_holder(db: &ADb, data_id: &str, clan_id: &str) -> Result<Holder, Failure> {
    if clan_id.is_empty() {
        return Err(bad_request(&t("api.clan_points_clan_missing")));
    }
    let clans = of_server(db, data_id).await?;
    let clan = clans.into_iter().find(|clan| clan.id == clan_id);
    let clan = clan.ok_or_else(|| {
        let why = t("api.clan_not_on_server");
        Failure::refused(StatusCode::NOT_FOUND, &why)
    })?;
    Ok(Holder {
        clan_id: clan.id,
        clan_name: clan.name,
        account: WHOLE_CLAN.to_string(),
    })
}

/// What can be taken: the whole clan has the points of all its lines, held until the
/// end for two removals at once not to take the same ones.
async fn available(
    transaction: &DatabaseTransaction,
    data_id: &str,
    holder: &Holder,
    season: i32,
) -> Result<i64, DbErr> {
    let mut lines = search!(contribution::Entity =>
        GuildId eq data_id, ClanId eq holder.clan_id.as_str(), Season eq season, asc Id);
    if !holder.is_whole_clan() {
        lines = lines.filter(contribution::Column::UserId.eq(holder.account.as_str()));
    }
    let points: Vec<i32> = lines
        .into_select()
        .select_only()
        .column(contribution::Column::Xp)
        .lock_exclusive()
        .into_tuple()
        .all(transaction)
        .await?;
    Ok(Iterator::sum(points.into_iter().map(i64::from)))
}

/// The line of the holder, for the answer.
async fn line_of(
    db: &ADb,
    data_id: &str,
    holder: &Holder,
    season: i32,
) -> Result<Option<Value>, DbErr> {
    let line = search!(contribution::Entity =>
        GuildId eq data_id, ClanId eq holder.clan_id.as_str(),
        UserId eq holder.account.as_str(), Season eq season)
    .first(db)
    .await?;
    Ok(line.as_ref().map(whole_row))
}

/// Writes the points and their line of the journal; gives what became of them and
/// the amount the journal shows.
async fn write(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    holder: &Holder,
    season: i32,
    asked: i64,
) -> Result<(Credited, i64), Failure> {
    let transaction = db.begin().await?;
    let mut amount = asked;
    if asked < 0 {
        let available = available(&transaction, data_id, holder, season).await?;
        if available <= 0 {
            return Err(bad_request(&t(if holder.is_whole_clan() {
                "api.clan_points_clan_has_none"
            } else {
                "api.clan_points_member_has_none"
            })));
        }
        amount = Ord::max(asked, -available);
    }
    let points = Points {
        may_go_below_zero: holder.is_whole_clan(),
        ..Points::new(&holder.clan_id, &holder.account, season, amount)
    };
    let credited = credit_in(&transaction, data_id, points).await?;
    // With what repaid a debt, which has its own line, negative.
    let written = credited.granted + credited.debt_repaid;
    let line = Line {
        clan_id: &holder.clan_id,
        user_id: &holder.account,
        amount: written,
        source: ADMIN,
        season,
        credit: 0,
    };
    write_line(&transaction, data_id, &line).await?;
    transaction.commit().await?;
    tell_credited(db, guild_id, points, &credited);
    relay(db, guild_id, &line, None);
    Ok((credited, written))
}

/// `POST /clans/points`.
pub async fn give_points(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let data_id = enter(db, &member, |rights| rights.can_configure).await?;
    let asked = amount_in(&sent)?;
    let state = SeasonState::read(db, guild_id).await?;
    let Some(state) = state else {
        let why = t("api.server_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let season = state.current_clan_season;
    let user_id = text(sent.get("userId"));
    let holder = if user_id.is_empty() {
        clan_holder(db, &data_id, text(sent.get("clanId"))).await?
    } else {
        member_holder(db, guild_id, &data_id, user_id).await?
    };
    let (credited, written) = write(db, guild_id, &data_id, &holder, season, asked).await?;

    let is_removal = asked < 0;
    let (action, way, to) = if is_removal {
        ("Retrait de points de clan", "Retrait", "sur le")
    } else {
        ("Ajout de points de clan", "Ajout", "au")
    };
    let mut details = format!(
        "{way} manuel de {} XP {to} clan \"{}\"",
        written.abs(),
        holder.clan_name
    );
    if user_id.is_empty() {
        details.push_str(" (global)");
    } else {
        details.push_str(&format!(" pour l'utilisateur {user_id}"));
    }
    if written != asked {
        details.push_str(&format!(
            " ({} demandés, borné par le total de la saison)",
            asked.abs()
        ));
    }
    let repaid = credited.debt_repaid;
    if repaid > 0 {
        details.push_str(&format!(
            " - dont {repaid} partis en remboursement de dette"
        ));
    }
    record_write(&engine, &member, action, &details).await;
    let line = line_of(db, &data_id, &holder, season).await?;
    Ok(Json(json!({
        "success": true,
        "granted": credited.granted,
        "debtRepaid": repaid,
        "contribution": line,
    }))
    .into_response())
}
