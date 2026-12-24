//! What is written from the lists of the sanctions, from their reports and from the
//! settings. A button sends the tab it is in and what that tab is filtered by
//! (`Place`): the page comes back as it was.
mod reports;
mod settings;

use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{self, Value},
        *,
    },
    success,
};

use super::{show, tab_named};
use crate::tab_pages::history::{Asked, DOSSIER};
use base::common::web::response::Failure;
use guild_moderation::given_sanctions::{
    sanction_changes::{self, Change},
    sanction_import,
};
use pages_core::dashboard::shared::{
    answers::route_answers::query_in,
    forms::htmx_forms::{
        check_action, check_token, is_from_htmx, leaving_for, moved_to, refused,
        with_failure_message,
    },
    page::member_visit::{OwnVisit, Visit},
    writing::translated_texts::{text, text_with},
};

pub use reports::{change_report, create_report, update_report};
pub use settings::{save_settings, switch_ban_notice};

pub(super) use pages_core::dashboard::shared::forms::htmx_forms::sent_field;

/// `POST /security/sanctions/bulk/{change}`: does it to the sanctions picked.
pub async fn change_picked(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let Some(change) = request.get_path("change").and_then(Change::named) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let member = &visit.member;
    sanction_changes::check_change(&engine.db, member, change).await?;
    let changed = if let Err(why) = check_action(&request).await {
        Err(why)
    } else {
        let ids = sent_field(&request, "sanctionIds").split(',');
        let ids: Vec<&str> = ids.filter(|id| !id.is_empty()).collect();
        sanction_changes::change_many(&engine, member, change, &ids).await
    };
    let said =
        changed.map(|count| Some(text_with("sc_bulk_done", &[("count", &count.to_string())])));
    let place = Place::of(&request);
    answer(&engine, &visit, request, place, said).await
}

/// `POST /security/sanctions/list/{sanction_id}/remove`
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let member = &visit.member;
    sanction_changes::check_removal(&engine.db, member).await?;
    let id = in_path(&request, "sanction_id");
    let removed = match check_action(&request).await {
        Ok(()) => sanction_changes::delete_one(&engine, member, &id).await,
        Err(why) => Err(why),
    };
    let said = removed.map(|()| Some(text("sc_infraction_deleted")));
    let place = Place::of(&request);
    answer(&engine, &visit, request, place, said).await
}

/// `POST /security/sanctions/deleted/{deletion_id}/restore`
pub async fn restore(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let member = &visit.member;
    sanction_changes::check_removal(&engine.db, member).await?;
    let id = in_path(&request, "deletion_id");
    let restored = match check_action(&request).await {
        Ok(()) => sanction_changes::restore(&engine, member, &id).await,
        Err(why) => Err(why),
    };
    let said = restored.map(|()| Some(text("sc_trash_restored")));
    let place = Place::of(&request);
    answer(&engine, &visit, request, place, said).await
}

/// `POST /security/sanctions/import`: `rows`, which the page read in a file, as
/// JSON.
pub async fn import(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let member = &visit.member;
    sanction_changes::check_moderation(&engine.db, member).await?;
    let imported = if let Err(why) = check_token(&request) {
        Err(why)
    } else {
        let rows = serde_json::from_str::<Value>(sent_field(&request, "rows")).unwrap_or_default();
        sanction_import::add(&engine, member, &rows, sent_field(&request, "source")).await
    };
    let said = imported.map(|imported| {
        let counts = [
            ("imported", imported.added.to_string()),
            ("skipped", imported.already_there.to_string()),
            ("errors", imported.refused.to_string()),
        ];
        let counts = counts
            .each_ref()
            .map(|(name, count)| (*name, count.as_str()));
        Some(text_with("sc_import_result_summary", &counts))
    });
    let place = Place::of(&request);
    answer(&engine, &visit, request, place, said).await
}

/// The tab the button is in, and what it is filtered by.
pub(super) struct Place {
    pub tab: &'static str,
    pub asked: Asked,
}

impl Place {
    /// Without the dossier: what it shows is written.
    pub(super) fn of(request: &Page) -> Self {
        let address = format!("/?{}", sent_field(request, "asked"));
        let asked = query_in::<Vec<(String, String)>>(&address);
        let asked = asked.map_or_else(|_| Asked::default(), |Query(asked)| Asked(asked));
        Self {
            tab: tab_named(sent_field(request, "tab")),
            asked: asked.without(&DOSSIER),
        }
    }

    fn opening(self, sanction: &str) -> Self {
        Self {
            asked: self.asked.opening(sanction),
            ..self
        }
    }
}

/// The page at `place` once it is written, saying what there is to say, or why it is
/// refused.
pub(super) async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    Place { tab, asked }: Place,
    written: Result<Option<String>, Failure>,
) -> Result<Response, Failure> {
    let page = asked.address(&super::address_of(tab, visit.guild_id()));
    let said = match written {
        Ok(said) => said,
        Err(why) => return Ok(refused(&request, why, &page).await),
    };
    if !is_from_htmx(&request.headers) {
        if let Some(said) = said {
            success!(request.notices => said);
        }
        return Ok(leaving_for(&request, &page));
    }
    let parts = moved_to(show(engine, visit, request, tab, asked).await?, &page);
    Ok(match said {
        Some(said) => with_failure_message(parts, &said),
        None => parts,
    })
}

pub(super) fn in_path(request: &Page, name: &str) -> String {
    request.get_path(name).unwrap_or_default().to_string()
}
