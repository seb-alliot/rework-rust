//! What the card says: the server, and how its owner does there.
use runique::chrono::NaiveDateTime;
use runique::sea_orm::DerivePartialModel;
use runique::{prelude::*, translation::Lang};

use base_database::data_server::{data_server, data_server_of};
use base_discord::{
    member_widgets::{Field, Fields, Widget},
    server_content::{
        invitations,
        server::{Server, member, server},
    },
};
use base_discord_people::identities::{banner_of, icon_of, splash_of};
use base_writing::format::grouped_number;
use entities_progression::member_level;
use entities_servers::member_profile;
use entities_team::{staff_activity, staff_member};
use guild_progression::levels::settings::LevelSettings;

const PICTURE_SIZE: u16 = 256;

/// The picture of an emoji of the application.
macro_rules! emoji {
    ($id:literal) => {
        concat!("https://cdn.discordapp.com/emojis/", $id, ".png")
    };
}
const MESSAGES: &str = emoji!("1519265291849170994");
const VOICE: &str = emoji!("1519265313911345234");
const LEVEL: &str = emoji!("1519265285251792927");
const SHIELD: &str = emoji!("1519265302968406096");

#[derive(DerivePartialModel)]
#[sea_orm(entity = "staff_member::Entity")]
struct Staff {
    id: String,
    grade: String,
    joined_staff_at: NaiveDateTime,
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "member_profile::Entity")]
struct Profile {
    username: Option<String>,
    message_count: i32,
    voice_time_seconds: i32,
}

/// The card of `user_id`; `None` for someone out of the staff, or a server
/// the bot can't reach.
pub(super) async fn of_member(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    lang: Lang,
) -> Result<Option<Widget>, DbErr> {
    let known = match server(guild_id).await {
        Ok(known) => known,
        Err(error) => {
            tracing::warn!(%error, guild_id, "serveur illisible pour le widget");
            return Ok(None);
        }
    };
    let Some(known) = (*known).as_ref() else {
        return Ok(None);
    };
    let data_id = data_server(db, guild_id).await;
    let staff_data_id = data_server_of(db, guild_id, staff_member::Entity).await;
    let level_data_id = data_server_of(db, guild_id, member_level::Entity).await;
    let staff =
        search!(staff_member::Entity => GuildId eq staff_data_id.as_str(), UserId eq user_id)
            .into_select()
            .into_partial_model::<Staff>();
    let profile = search!(member_profile::Entity => GuildId eq data_id, UserId eq user_id)
        .into_select()
        .into_partial_model::<Profile>();
    let xp = search!(member_level::Entity => GuildId eq level_data_id, UserId eq user_id)
        .into_select()
        .select_only()
        .column(member_level::Column::Xp)
        .into_tuple::<i32>();
    let (staff, profile, xp) = tokio::try_join!(staff.one(db), profile.one(db), xp.one(db))?;
    let Some(staff) = staff else {
        return Ok(None);
    };
    let level = match xp {
        Some(xp) => {
            let settings = LevelSettings::read(db, guild_id).await?;
            settings.curve.level_of(i64::from(xp))
        }
        None => 0,
    };
    let score = score_of(db, &staff_data_id, &staff.id).await?;
    let (messages, voice_seconds) = profile.as_ref().map_or((0, 0), |profile| {
        (profile.message_count, profile.voice_time_seconds)
    });
    let here = member(guild_id, user_id).await.ok();
    let here = here.as_deref().and_then(Option::as_ref);
    let username = here
        .map(|here| here.user.username.clone())
        .or_else(|| profile.and_then(|profile| profile.username))
        .unwrap_or_else(|| user_id.to_string());

    let icon = icon_of(known, PICTURE_SIZE).unwrap_or_default();
    let invitation_picture = splash_of(known, PICTURE_SIZE)
        .or_else(|| banner_of(known, PICTURE_SIZE))
        .unwrap_or_else(|| icon.clone());
    let grade = grade_name(&staff.grade, lang);
    let count = |number: i64| grouped_number(number, lang.code());
    let voice = count(i64::from(voice_seconds.div_euclid(60)));
    let name = known.name.as_str();

    let dynamic = vec![
        Field::picture("serveur.logo", icon),
        Field::text("user.staffRank", grade.as_str()),
        Field::text("server.name", name),
        Field::text(
            "serveur.membersCount",
            count(known.member_count.unwrap_or_default()),
        ),
        Field::text(
            "user.staffSinceTo",
            staff.joined_staff_at.format("%d/%m/%Y").to_string(),
        ),
        Field::picture("user.statMessage.image", MESSAGES),
        Field::text("user.statMessage.title", "Message count :"),
        Field::text("user.statMessage.description", count(i64::from(messages))),
        Field::picture("user.statVocal.image", VOICE),
        Field::text("user.statVocal.title", "Vocal Count :"),
        Field::text("user.statVocal.description", format!("{voice} min")),
        Field::picture("user.level.image", LEVEL),
        Field::text("user.level.title", "Level :"),
        Field::text("user.level.description", format!("{level} lvl")),
        Field::picture("user.statStaffScore.image", SHIELD),
        Field::text("user.statStaffScore.title", "Staff Score :"),
        Field::text("user.statStaffScore.description", format!("{score} points")),
        Field::text("user.staffRankHero", grade.as_str()),
        Field::text("serveur.name", name),
        Field::picture("server.images.invite", invitation_picture),
        Field::text("server.invite.name", name),
        Field::text("server.invite.description", invitation_to(known).await),
    ];
    Ok(Some(Widget {
        username: Some(username),
        data: Fields { dynamic },
    }))
}

/// What the member did a day on average over the last thirty they were
/// active, 100 at the most.
async fn score_of(db: &ADb, data_id: &str, staff_id: &str) -> Result<i64, DbErr> {
    const DAYS: u64 = 30;

    let days: Vec<(i32, i32)> = search!(staff_activity::Entity =>
        GuildId eq data_id, StaffUserId eq staff_id, desc ActivityDate)
    .limit(DAYS)
    .into_select()
    .select_only()
    .columns([
        staff_activity::Column::MessageCount,
        staff_activity::Column::VoiceMinutes,
    ])
    .into_tuple()
    .all(db)
    .await?;
    if days.is_empty() {
        return Ok(0);
    }
    let done: i64 = days
        .iter()
        .map(|(messages, minutes)| i64::from(*messages) + i64::from(*minutes))
        .sum();
    let average = (done as f64 / days.len() as f64).round() as i64;
    Ok(Ord::min(average, 100))
}

fn grade_name(grade: &str, lang: Lang) -> String {
    match grade {
        "HELPER" => "Helper".to_string(),
        "MODERATOR" => lang.get("bot.y4_widgetService_grade_moderator").to_string(),
        "ADMIN" => "Admin".to_string(),
        "OWNER" => lang.get("bot.y4_widgetService_grade_owner").to_string(),
        named => named.to_string(),
    }
}

/// The server's own invitation, else one that never ends; empty without any.
async fn invitation_to(server: &Server) -> String {
    if let Some(own) = &server.vanity_url_code {
        return format!("discord.gg/{own}");
    }
    let invitations = invitations::of_server(server.id()).await;
    let invitations = invitations.unwrap_or_else(|error| {
        tracing::debug!(%error, "invitations illisibles pour le widget");
        Vec::new()
    });
    let lasting = invitations
        .iter()
        .find(|invitation| invitation.max_age == Some(0));
    lasting.map_or_else(String::new, |lasting| {
        format!("discord.gg/{}", lasting.code)
    })
}
