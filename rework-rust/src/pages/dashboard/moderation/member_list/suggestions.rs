//! `/members/suggestions`, asked for once nobody is found: the filters which, lifted,
//! would find someone.
use runique::{http::request::Request as Page, prelude::*};
use tokio::task::JoinSet;

use super::{
    asked::{ALL_LIFTED, Search},
    found_members::Answer,
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use guild_members::directory::search;
use tools::{
    answers::route_answers::{query_in, read_answer},
    writing::translated_texts::{number, text, text_with},
};

const TEMPLATE: &str = "pages/dashboard/moderation/_member_suggestions.html";

#[derive(Serialize)]
struct Suggestions {
    title: String,
    found: Vec<Suggestion>,
}

#[derive(Serialize)]
struct Suggestion {
    label: String,
    count: String,
    href: String,
}

pub(super) async fn suggest(visit: Visit, request: Page) -> Result<Response, Failure> {
    let relaxed = Search::checked(request.query().unwrap_or_default()).relaxed();
    let mut counts = JoinSet::new();
    for (place, (_, search)) in relaxed.iter().enumerate() {
        let (engine, member, path) = (
            visit.engine(),
            visit.member.clone(),
            search.counting_route(),
        );
        counts.spawn(async move {
            let read = async { search::read(engine, member, query_in(&path)?).await };
            let answer = read_answer::<Answer>(read).await;
            (place, answer.map_or(0, |answer| answer.total_found))
        });
    }
    let mut totals = vec![0; relaxed.len()];
    while let Some(counted) = counts.join_next().await {
        // One that fails is only missing: the list is empty all the same.
        if let Ok((place, total)) = counted {
            totals[place] = total;
        }
    }
    let mut hits: Vec<_> = relaxed.into_iter().zip(totals).collect();
    hits.retain(|(_, total)| *total > 0);
    // Lifting everything only helps when no filter is enough alone.
    if hits.len() > 1 {
        hits.retain(|((label, _), _)| *label != ALL_LIFTED);
    }
    let found = hits.into_iter().map(|((label, search), total)| Suggestion {
        label: text(label),
        count: text_with("mb_suggest_count", &[("count", &number(total))]),
        href: search.address(visit.guild_id()),
    });
    let page = Suggestions {
        title: text("mb_suggest_title"),
        found: found.collect(),
    };
    Ok(visit.show_part(TEMPLATE, "suggestions", &page).await)
}
