//! The guild of the player, the directory of the others, the village and the war of the
//! teams.
mod directory;
mod forms;
mod own_guild;
mod sheet;
mod texts;
mod village;
mod war;

pub use self::{
    directory::DirectoryScreen, own_guild::GuildScreen, village::VillageScreen, war::WarScreen,
};

use self::{own_guild::LeavingScreen, sheet::GuildSheet};
use crate::hub::TypedAmount;
use discord_game_screens::{Route, Screen, Seat};
use discord_shared::{
    checks::failures::Failed,
    screens::forms::Form,
    sending::calls::{ComponentCall, FormCall},
};
use guild_adventures::guilds::{
    edition::{edit, led},
    founding::found,
    membership::{join, join_named, leave},
    treasury::deposit,
    village::build,
};
use guild_progression::refusals::Stopped;

/// What `rpg:nav:` calls them.
pub const GUILD: &str = "guild";
pub const DIRECTORY: &str = "guilds";
pub const VILLAGE: &str = "village";
pub const WAR: &str = "clanwar";
/// The sheet of a guild, on the messages sent before the menu of the directory.
const SHEET: &str = "guildprofile";

/// `false` for a button that is about none of them.
pub async fn pressed(
    seat: &Seat<'_>,
    pressed: &ComponentCall,
    route: &Route<'_>,
) -> Result<bool, Failed> {
    let chosen = pressed.values.first().map(String::as_str);
    let sheet_of = |id: Option<&str>| GuildSheet {
        guild_id: id.unwrap_or_default().to_string(),
    };
    let open = |form: Form| async move { seat.call.open_form(&form).await };
    match (route.action, route.part(0)) {
        ("nav", Some(GUILD)) | ("guildleaveno", _) => GuildScreen.show(seat).await?,
        ("nav", Some(DIRECTORY)) => DirectoryScreen.show(seat).await?,
        ("nav", Some(VILLAGE)) => VillageScreen.show(seat).await?,
        ("nav", Some(WAR)) => WarScreen::of(route.part(1)).show(seat).await?,
        ("nav", Some(SHEET)) => sheet_of(route.part(1)).show(seat).await?,
        ("guildview", _) => sheet_of(chosen).show(seat).await?,
        ("warscope", _) => WarScreen::of(chosen).show(seat).await?,
        ("villagebuild", _) => {
            let done = built(seat, chosen.unwrap_or_default()).await;
            VillageScreen.show_done(seat, done).await?;
        }
        ("guildjoinid", asked) => {
            let joined = join(seat, asked.unwrap_or_default()).await;
            let done =
                joined.map(|guild| seat.said_with("rpg_guild_joined", &[("name", &guild.name)]));
            GuildScreen.show_done(seat, done).await?;
        }
        ("guildleaveask", _) => LeavingScreen.show(seat).await?,
        ("guildleaveyes", _) => {
            let done = leave(seat).await.map(|()| String::new());
            GuildScreen.show_done(seat, done).await?;
        }
        ("guildcreateopen", _) => open(forms::founding(seat)).await?,
        ("guildjoinopen", _) => open(forms::joining(seat)).await?,
        ("guilddepositopen", _) => open(forms::deposit(seat)).await?,
        // Refused before the form opens: three fields would be typed for nothing.
        ("guildeditopen", _) => {
            let guild = led(
                seat,
                "rpg_guild_edit_no_guild",
                "rpg_guild_edit_leader_only",
            )
            .await;
            match guild {
                Ok(guild) => open(forms::edition(seat, &guild)).await?,
                Err(why) => seat.refuse(why).await?,
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

/// `false` for a form that isn't about the guilds.
pub async fn sent(seat: &Seat<'_>, form: &FormCall, route: &Route<'_>) -> Result<bool, Failed> {
    let text = |field: &str| form.text(field).unwrap_or_default();
    let (name, description) = (text(forms::NAME), text(forms::DESCRIPTION));
    let done = match route.action {
        forms::FOUNDING => found(seat, name, description).await.map(|()| String::new()),
        forms::JOINING => join_named(seat, name).await.map(|_| String::new()),
        forms::DEPOSIT => deposited(seat, form).await,
        forms::EDITION => edit(seat, name, text(forms::EMBLEM), description)
            .await
            .map(|guild| {
                let values = [
                    ("emoji", guild.emoji.as_str()),
                    ("name", guild.name.as_str()),
                ];
                seat.said_with("rpg_guild_edit_done", &values)
            }),
        _ => return Ok(false),
    };
    GuildScreen.show_done(seat, done).await?;
    Ok(true)
}

async fn built(seat: &Seat<'_>, building_id: &str) -> Result<String, Stopped> {
    let lang = seat.call.lang;
    let built = build(seat, building_id, lang).await?;
    let building = built.building;
    Ok(seat.said_with(
        "rpg_village_built",
        &[
            ("emoji", building.emoji),
            ("name", &building.name(lang)),
            ("level", &built.level.to_string()),
            ("effect", &building.effect(lang, built.level)),
            ("treasury", &built.treasury.to_string()),
        ],
    ))
}

async fn deposited(seat: &Seat<'_>, form: &FormCall) -> Result<String, Stopped> {
    let amount = form.amount()?;
    Ok(match deposit(seat, amount).await? {
        Some(level) => seat.said_with(
            "rpg_guild_deposit_levelup_desc",
            &[("level", &level.to_string())],
        ),
        None => seat.said_with("rpg_guild_deposit_desc", &[("amount", &amount.to_string())]),
    })
}
