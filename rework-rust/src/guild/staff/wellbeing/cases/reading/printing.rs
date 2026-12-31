//! `POST /wellbeing/cases/{case_id}/export`: a case to print. It is written down, and the
//! page puts the name of who prints it across the sheet.
use runique::{prelude::*, sea_orm::TransactionTrait};

use crate::{
    Cell,
    cases::{
        CaseInPath,
        case_record::{add_events, locked},
        reading::whole_case::{ShownWholeCase, WholeCase},
    },
    check_session,
};
use base_database::db::now;
use base_web::response::Failure;
use base_writing::format::IsoDate;
use guild_core::access::Own;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PrintedAnswer<'a> {
    item: ShownWholeCase<'a>,
    exported_by: &'a str,
    exported_by_id: &'a str,
    exported_at: IsoDate,
}

pub async fn export(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(CaseInPath { case_id }): Path<CaseInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let cell = Cell::enter_as_team(db, member).await?;
    check_session(&cell.member)?;

    let transaction = db.begin().await?;
    locked(&transaction, &cell, &case_id).await?;
    let exported_at = now();
    add_events(&transaction, &cell, &case_id, &[("EXPORTED", None)]).await?;
    transaction.commit().await?;

    let details = format!("Dossier {case_id} exporté.");
    let action = "Export Cellule de suivi";
    cell.noted(&engine, "Sécurité", action, &details).await;
    cell.tell_case_change(db, "exporté", Vec::new());
    let case = WholeCase::read(db, &case_id).await?;
    let printed = PrintedAnswer {
        item: case.shown(),
        exported_by: cell.user_name(),
        exported_by_id: cell.user_id(),
        exported_at: IsoDate(exported_at),
    };
    Ok(Json(printed).into_response())
}
