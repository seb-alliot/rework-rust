//! What `/state` answers, for the pages that read the settings of the server in it.
use runique::serde::de::DeserializeOwned;

use base::common::web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use guild_full_state as state;
use tools::answers::route_answers::{query_in, read_answer};

/// What `/state` gives the member of the settings of their server.
pub async fn read_state<T: DeserializeOwned>(visit: &Visit) -> Option<T> {
    read_answer(async {
        let everything = query_in("/state")?;
        let state = state::state(visit.engine(), visit.member.clone(), everything);
        Ok::<_, Failure>(state.await)
    })
    .await
}
