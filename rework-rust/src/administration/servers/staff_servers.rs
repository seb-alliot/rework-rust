//! `POST /api/admin/staff-servers/reconcile`: the servers of the staff take
//! again the plan of the community's they are linked to.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use base_web::response::Failure;
use bot_administrators::{Admin, Decision};
use guild_staff_server::inherited_plan::{Followed, follow_every};

/// What became of the servers of the staff.
#[derive(Serialize)]
struct Counts {
    checked: usize,
    inherited: usize,
    released: usize,
    unchanged: usize,
}

#[derive(Serialize)]
struct ReconciledAnswer {
    ok: bool,
    #[serde(flatten)]
    counts: Counts,
}

pub async fn reconcile(
    Extension(engine): Extension<AEngine>,
    admin: Admin,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let servers = follow_every(&engine).await?;

    let (mut inherited, mut released, mut unchanged) = (0, 0, 0);
    for followed in &servers {
        match followed {
            Some(Followed::Inherited) => inherited += 1,
            Some(Followed::Released) => released += 1,
            Some(Followed::Unchanged) | None => unchanged += 1,
        }
    }

    let counts = Counts {
        checked: servers.len(),
        inherited,
        released,
        unchanged,
    };
    let decision = Decision {
        action: "staff_server.reconcile",
        summary: format!(
            "Serveurs staff réconciliés : {inherited} alignés, {released} détachés sur {}",
            counts.checked
        ),
        metadata: Some(json!(counts)),
        ..Default::default()
    };
    admin.log(db, decision).await;
    Ok(Json(ReconciledAnswer { ok: true, counts }).into_response())
}
