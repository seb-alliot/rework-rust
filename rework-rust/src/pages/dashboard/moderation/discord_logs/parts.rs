//! What htmx and the browser ask for besides the page: more days, an entry, a file.
use runique::{http::request::Request as Page, prelude::*};

use super::{
    feed::{
        EXPORT_PATH, PATH,
        address::{Address, Asked},
        desk::Desk,
        export::{ExportWindow, FileChoices, MOST_LINES, SAMPLE},
        reading::may_read,
        saved_views::ViewCreation,
    },
    show_part,
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use tools::{forms::htmx_forms::is_from_htmx, page::page_links::link_to};

fn unknown() -> Response {
    StatusCode::NOT_FOUND.into_response()
}

/// `GET /logs/days`: those under the last one shown.
pub async fn earlier_days(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked: Asked = request.query().unwrap_or_default();
    let opened = Desk::open(&engine, &visit, &request).await?;
    let Some((_, desk)) = opened.filter(|(_, desk)| !desk.is_off) else {
        return Ok(unknown());
    };
    let days = desk.more_days(&asked.address(None), &asked.after).await?;
    Ok(show_part(request, "days", days))
}

/// `GET /logs/news`: how many entries came since the list was read.
pub async fn news(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked: Asked = request.query().unwrap_or_default();
    let since = asked.since.parse().ok();
    let Some(since) = since.and_then(DateTime::from_timestamp_millis) else {
        return Ok(StatusCode::BAD_REQUEST.into_response());
    };
    let opened = Desk::open(&engine, &visit, &request).await?;
    let Some((_, desk)) = opened.filter(|(_, desk)| !desk.is_off) else {
        return Ok(unknown());
    };
    let news = desk.news(&asked.address(None), since).await?;
    Ok(show_part(request, "news", news))
}

/// `GET /logs/entries/{entry_id}`: beside the list; the whole page without script.
pub async fn entry_detail(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked: Asked = request.query().unwrap_or_default();
    let id = request.get_path("entry_id").unwrap_or_default().to_string();
    let address = asked.address(None);
    if !is_from_htmx(&request.headers) {
        let page = address.to(visit.guild_id(), PATH, &[("entry", &id)]);
        return Ok(Redirect::to(&page).into_response());
    }
    let opened = Desk::open(&engine, &visit, &request).await?;
    let Some((_, desk)) = opened.filter(|(_, desk)| !desk.is_off) else {
        return Ok(unknown());
    };
    Ok(match desk.detail(&address, &id).await? {
        Some(detail) => show_part(request, "detail", detail),
        None => unknown(),
    })
}

/// `GET /logs/views/new`: the window that keeps what is shown.
pub async fn view_creation(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked: Asked = request.query().unwrap_or_default();
    let opened = Desk::open(&engine, &visit, &request).await?;
    let Some((_, desk)) = opened.filter(|(_, desk)| !desk.is_off) else {
        return Ok(unknown());
    };
    let names = desk.names().await;
    let creation = ViewCreation::of(&asked.address(None), &names);
    Ok(show_part(request, "creation", creation))
}

/// What the file holds, and what it is taken from.
struct AskedFile {
    choices: FileChoices,
    address: Address,
}

fn asked_file(request: &Page) -> AskedFile {
    let asked: Asked = request.query().unwrap_or_default();
    let sent: Vec<(String, String)> = request.query().unwrap_or_default();
    let choices = FileChoices::asked(&sent);
    let mut address = asked.address(None);
    if choices.is_whole {
        address.view = address.view.unfiltered();
    }
    AskedFile { choices, address }
}

/// `GET /logs/export`: the window that picks what the file holds.
pub async fn export_window(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked: Asked = request.query().unwrap_or_default();
    let opened = Desk::open(&engine, &visit, &request).await?;
    let Some((_, desk)) = opened.filter(|(_, desk)| !desk.is_off) else {
        return Ok(unknown());
    };
    let shown = asked.address(None);
    if !may_read(&visit, desk.db, shown.view.source).await? {
        return Ok(unknown());
    }
    let mut whole = shown.clone();
    whole.view = whole.view.unfiltered();
    let (of_view, of_all) = (desk.reader(&shown), desk.reader(&whole));
    let (sample, count, count_of_all, names) = tokio::join!(
        of_view.whole(of_view.window(), SAMPLE),
        of_view.count(),
        of_all.count(),
        desk.names(),
    );
    let guild_id = visit.guild_id();
    let window = ExportWindow::of(
        &shown,
        (
            link_to(guild_id, &format!("{EXPORT_PATH}/file")),
            link_to(guild_id, &format!("{EXPORT_PATH}/summary")),
        ),
        (count?, count_of_all?),
        &sample?,
        &names,
    );
    Ok(show_part(request, "export", window))
}

/// `GET /logs/export/summary`: the size of the file, as its choices change.
pub async fn export_summary(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let AskedFile { choices, address } = asked_file(&request);
    let opened = Desk::open(&engine, &visit, &request).await?;
    let Some((_, desk)) = opened.filter(|(_, desk)| !desk.is_off) else {
        return Ok(unknown());
    };
    if !may_read(&visit, desk.db, address.view.source).await? {
        return Ok(unknown());
    }
    let reader = desk.reader(&address);
    let (sample, count, names) = tokio::join!(
        reader.whole(reader.window(), SAMPLE),
        reader.count(),
        desk.names(),
    );
    let footer = choices.footer(&sample?, count?, &names);
    Ok(show_part(request, "footer", footer))
}

/// `GET /logs/export/file`
pub async fn export_file(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let AskedFile { choices, address } = asked_file(&request);
    let opened = Desk::open(&engine, &visit, &request).await?;
    let Some((_, desk)) = opened.filter(|(_, desk)| !desk.is_off) else {
        return Ok(unknown());
    };
    if !may_read(&visit, desk.db, address.view.source).await? {
        return Ok(unknown());
    }
    let reader = desk.reader(&address);
    let (entries, mut names) =
        tokio::join!(reader.whole(reader.window(), MOST_LINES), desk.names());
    let entries = entries?;
    names.name_members(&visit, entries.iter()).await;
    Ok(choices.file(&entries, &names, address.view.source.key()))
}
