//! `/dashboard/{guild_id}/analytics/servers/{server_id}/{tab}`: the sheet of a
//! server, this one or another, as `ServerDetailsModal.svelte`. It has an address
//! of its own in place of a window over the page; the servers and the tags lead to
//! it.
mod answer;
mod assets;
mod members;
mod moderation;
mod opened_server;
mod overview;
mod routes;
mod texts;

use runique::{
    axum::extract::rejection::PathRejection,
    prelude::{serde_json::json, *},
};

use self::answer::{Answer, Holder};
use assets::{discord_image, emoji_name, sticker_name};
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use dashboard_frame::{
    layout::page_frame,
    people::shown_members::{MemberFiles, ShownMember},
    visit::member_visit::Visit,
};
use guild_analytics::tagged_servers;
use opened_server::{Opened, Sheet, Tag};
use server_analytics_frame::{
    PATH,
    drawing::chart_card::{SERIES, day_and_month, written_number},
};
use tools::{
    answers::route_answers::{path_of, read_long_answer_or_say},
    figures::charts::{Chart, Kind, Plot, Series},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        local_dates::{LocalDate, Written},
        translated_texts::{Texts, text, text_with},
    },
};

pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/general/server_sheet.html";

const TAGS_AUTOMOD: &str = "/security/filters/tags";

const TAGS_MODULE: &str = "raid_protection";

const OVERVIEW: &str = "overview";

const MEMBERS: &str = "members";

const MODERATION: &str = "moderation";

const ASSETS: &str = "assets";

/// The members pictured beside the server.
const PICTURES: usize = 3;

#[derive(Deserialize)]
pub struct InPath {
    server_id: String,
    tab: Option<String>,
}

/// What `pages/dashboard/general/server_sheet.html` shows.
#[derive(Serialize)]
struct ServerPage {
    name: String,
    /// `None` when it couldn't be read, or nobody here is linked to that server.
    sheet: Option<Sheet>,
    /// Why there is no sheet.
    refusal: Option<String>,
    text: &'static Texts,
}

/// A member who wears the tag of the server.
#[derive(Serialize)]
struct Wearer {
    member: ShownMember,
    account: String,
    /// When they took it.
    since: Option<LocalDate>,
    tag: Tag,
}

pub async fn server_sheet(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let (id, wanted) = match in_path {
        Ok(Path(InPath { server_id, tab })) if is_discord_id(&server_id) => (server_id, tab),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let path = format!("/analytics/servers/{id}");
    let (shell, zone, answer) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        visit.timezone(&engine),
        read_long_answer_or_say::<Answer>(async {
            tagged_servers::sheet::read(
                visit.engine(),
                visit.member.clone(),
                path_of(json!([visit.guild_id(), &id]))?,
            )
            .await
        }),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let name = answer
        .as_ref()
        .ok()
        .and_then(|answer| answer.server.name.clone())
        .unwrap_or_else(|| text_with("anx_tags_private_server", &[("id", &id)]));
    let here = link_to(visit.guild_id(), &path);
    let sheet = match &answer {
        Err(_) => None,
        Ok(answer) => {
            let files = MemberFiles::of(&visit, &state);
            let opened = Opened {
                visit: &visit,
                files: &files,
                zone: &zone,
                answer,
                id: &id,
                name: &name,
                here: &here,
                sees_tags_automod: visit.member.access.can_manage_settings()
                    || state.may_view(TAGS_MODULE),
            };
            Some(opened.sheet(wanted.as_deref()).await)
        }
    };
    let page = ServerPage {
        name,
        sheet,
        refusal: answer.err(),
        text: kept_texts(texts::TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "page", &page).await)
}

impl Wearer {
    fn of(opened: &Opened<'_>, holder: &Holder) -> Self {
        let account = holder.username.as_deref();
        Self {
            member: opened.files.show(
                &holder.user_id,
                Some(&holder.name),
                holder.avatar_url.as_deref(),
            ),
            account: account
                .filter(|account| !account.is_empty())
                .map(|account| format!("@{account}"))
                .unwrap_or_default(),
            since: holder
                .updated_at
                .as_ref()
                .map(|date| LocalDate::of(date, Written::ShortDay, opened.zone)),
            tag: Tag::of(&holder.tag, holder.badge_url.as_deref()),
        }
    }
}

/// A bar a day. `label`: what is counted.
fn day_bars(label: &str, days: impl Iterator<Item = (String, f64)>) -> Chart {
    let (names, values): (Vec<String>, Vec<Option<f64>>) = days
        .map(|(date, count)| (day_and_month(&date), Some(count)))
        .unzip();
    Plot {
        color: SERIES[0],
        names,
        series: vec![Series {
            label: text(label),
            kind: Kind::Main,
            values,
        }],
        range: None,
        has_bars: true,
        written: &written_number,
    }
    .draw()
}
