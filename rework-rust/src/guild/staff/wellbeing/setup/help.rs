//! What links the cell to the members: the resources it gives, the messages
//! that worry it, and the texts of its message in a channel.
use reqwest::Url;
use runique::{
    prelude::{
        Serialize,
        serde_json::{Map, Value, json},
        *,
    },
    translation::Lang,
};
use std::borrow::Cow;

use super::customization::{objects, trimmed};
use crate::Cell;
use base_database::db::now;
use base_discord_people::identities;
use base_redis::server_language;
use base_web::{
    request::JsonBody,
    response::{Failure, done},
};
use base_writing::format::IsoDate;
use entities_support::{wellbeing_config as config, wellbeing_distress_signal as signal};
use guild_core::{
    access::{InGuild, Own},
    language,
};

const MOST_RESOURCES: usize = 10;
const MOST_SIGNALS: u64 = 50;

/// The size asked for a picture nobody sees here.
const PICTURE: u16 = 64;

/// The models of the message, and the text of each one.
pub(super) const PANELS: [(&str, &str); 4] = [
    ("listening", "bot.wbc_panel_text"),
    ("short", "bot.wbc_panel_text_short"),
    ("staff", "bot.wbc_panel_text_staff"),
    ("anonymous", "bot.wbc_panel_text_anonymous"),
];

#[derive(Serialize)]
pub struct ResourcesAnswer<'a> {
    pub resources: Vec<Resource<'a>>,
}

/// Where the cell sends who needs help.
#[derive(Serialize)]
pub struct Resource<'a> {
    label: &'a str,
    phone: Option<&'a str>,
    url: Option<&'a str>,
    description: Option<&'a str>,
    locale: Option<&'a str>,
}

/// `GET /wellbeing/resources`.
pub async fn read_resources(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let cell = Cell::enter_as_team_or_director(&engine.db, member).await?;
    let resources = resources_of(cell.config.as_ref());
    Ok(Json(ResourcesAnswer { resources }).into_response())
}

/// The resources the cell wrote.
pub fn resources_of(config: Option<&config::Model>) -> Vec<Resource<'_>> {
    config
        .map(|config| checked(&config.resources))
        .unwrap_or_default()
}

/// The same as the message a member receives, from the cell of the server `guild_name`:
/// in French, as the bot writes it.
// Bot: wellbeingReportPolicy.ts, `resourcesMessage`.
pub fn in_words(guild_name: &str, resources: &[Resource<'_>]) -> String {
    let head = Lang::from("fr").get("api.wellbeing_resources_message");
    let mut text = head.replacen("{}", guild_name, 1);
    for resource in resources {
        text.push_str(&format!("\n- **{}**", resource.label));
        let details: Vec<&str> = [resource.phone, resource.url]
            .into_iter()
            .flatten()
            .collect();
        if !details.is_empty() {
            text.push_str(&format!(" : {}", details.join(" · ")));
        }
        if let Some(description) = resource.description {
            text.push_str(&format!("\n  {description}"));
        }
    }
    text
}

/// Those of the language `locale` and those for everybody. Without any, all of them: a
/// number in another language is better than none.
pub fn for_language<'a>(resources: Vec<Resource<'a>>, locale: Option<&str>) -> Vec<Resource<'a>> {
    let language = locale.and_then(|locale| locale.get(..2));
    let is_for_them = |resource: &Resource<'_>| {
        let theirs = resource.locale;
        theirs.is_none_or(|theirs| language.is_some_and(|own| own.eq_ignore_ascii_case(theirs)))
    };
    if resources.iter().any(is_for_them) {
        resources.into_iter().filter(is_for_them).collect()
    } else {
        resources
    }
}

fn checked(list: &Value) -> Vec<Resource<'_>> {
    objects(list)
        .filter_map(resource)
        .take(MOST_RESOURCES)
        .collect()
}

/// `PUT /wellbeing/resources`: `{ resources }`, the whole list.
pub async fn write_resources(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let cell = Cell::enter_as_team(&engine.db, member).await?;
    let resources = sent.get("resources").map(checked).unwrap_or_default();
    let changes = config::ActiveModel {
        guild_id: Set(cell.guild_id().to_owned()),
        resources: Set(json!(resources)),
        ..Default::default()
    };
    changes.update(&engine.db).await?;

    let details = format!("{} ressource(s) d'aide enregistrée(s).", resources.len());
    let action = "Ressources Cellule de suivi";
    cell.noted(&engine, "Manuel", action, &details).await;
    Ok(Json(ResourcesAnswer { resources }).into_response())
}

/// `None` for one without a name.
fn resource(raw: &Map<String, Value>) -> Option<Resource<'_>> {
    let locale = raw.get("locale").and_then(Value::as_str);
    let locale = locale
        .filter(|locale| locale.len() == 2 && locale.bytes().all(|byte| byte.is_ascii_lowercase()));
    // A link is sent to members: only to a web page.
    let url = trimmed(raw.get("url"), 300)
        .filter(|url| Url::parse(url).is_ok_and(|url| matches!(url.scheme(), "http" | "https")));
    Some(Resource {
        label: trimmed(raw.get("label"), 80)?,
        phone: trimmed(raw.get("phone"), 30),
        url,
        description: trimmed(raw.get("description"), 200),
        locale,
    })
}

#[derive(Serialize)]
pub struct SignalsAnswer<'a> {
    pub signals: Vec<ListedHelpSignal<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedHelpSignal<'a> {
    pub id: &'a str,
    pub user_id: &'a str,
    pub user_name: &'a str,
    pub url: String,
    pub created_at: IsoDate,
}

/// `GET /wellbeing/signals`: the messages to look at, by their link, never
/// their text. One of the member's own stays hidden from them.
pub async fn read_signals(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;
    let guild_id = cell.guild_id();
    let signals = search!(signal::Entity =>
        GuildId eq guild_id,
        HandledAt isnull,
        UserId ne cell.user_id(),
        desc CreatedAt)
    .limit(MOST_SIGNALS)
    .all(db)
    .await?;
    let authors: HashSet<&str> = signals
        .iter()
        .map(|signal| signal.user_id.as_str())
        .collect();
    let authors: Vec<&str> = authors.into_iter().collect();
    let names = identities::of_members(db, guild_id, &authors, PICTURE).await?;
    let signals: Vec<_> = signals
        .iter()
        .map(|signal| {
            let name = names.get(&signal.user_id).map(|who| who.name.as_str());
            let (channel, message) = (&signal.channel_id, &signal.message_id);
            ListedHelpSignal {
                id: &signal.id,
                user_id: &signal.user_id,
                user_name: name.unwrap_or(&signal.user_id),
                url: format!("https://discord.com/channels/{guild_id}/{channel}/{message}"),
                created_at: IsoDate(signal.created_at),
            }
        })
        .collect();
    Ok(Json(SignalsAnswer { signals }).into_response())
}

#[derive(Deserialize)]
pub struct SignalInPath {
    signal_id: String,
}

/// `POST /wellbeing/signals/{signal_id}/dismiss`: nothing to worry about. Never
/// by who wrote the message.
pub async fn dismiss_signal(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(SignalInPath { signal_id }): Path<SignalInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;
    let dismissed = signal::Entity::update_many()
        .set(signal::ActiveModel {
            handled_at: Set(Some(now())),
            handled_by_id: Set(Some(cell.user_id().to_owned())),
            handled_by_name: Set(Some(cell.user_name().to_owned())),
            outcome: Set(Some("DISMISSED".to_owned())),
            ..Default::default()
        })
        .filter(signal::Column::Id.eq(signal_id))
        .filter(signal::Column::GuildId.eq(cell.guild_id()))
        .filter(signal::Column::HandledAt.is_null())
        .filter(signal::Column::UserId.ne(cell.user_id()))
        .exec(db)
        .await?;
    if dismissed.rows_affected == 0 {
        return Err(Failure::unknown("api.wellbeing_signal_not_found"));
    }

    let action = "Signal Cellule de suivi";
    let details = "Signal de détresse écarté.";
    cell.noted(&engine, "Manuel", action, details).await;
    Ok(done())
}

#[derive(Serialize)]
pub struct TemplatesAnswer<'a> {
    pub templates: Vec<ListedTemplate<'a>>,
}

#[derive(Serialize)]
pub struct ListedTemplate<'a> {
    pub id: &'a str,
    pub text: Cow<'a, str>,
}

/// `GET /wellbeing/report-panel/templates`: in the server's language.
pub async fn read_panels(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let cell = Cell::enter_as_team(&engine.db, member).await?;
    let chosen = server_language::chosen(&engine, cell.guild_id()).await;
    let lang: Lang = language::spoken(cell.guild_id(), chosen.as_deref()).await;
    let templates: Vec<_> = PANELS
        .iter()
        .map(|(id, text)| ListedTemplate {
            id,
            text: lang.get(text),
        })
        .collect();
    Ok(Json(TemplatesAnswer { templates }).into_response())
}
