//! `/dashboard/{guild_id}/profile`, as `Profile.svelte`: the reader's own
//! profile, or with `/profile/{user_id}` a member's. A tab follows in the
//! address: the staff file, the staff member's activity, what the server knows
//! of the member, and on one's own profile the rank card and the API keys.
mod api_keys;
mod community;
mod dates;
mod figures;
mod identity;
mod routes;
// The member picks their card in their own space too.
pub mod rank_card;
pub mod saved;
mod staff_activity;
mod staff_overview;
mod texts;
pub mod writes;

pub use routes::routes;
use runique::{
    axum::extract::rejection::PathRejection, http::request::Request as Page, prelude::*,
};

use self::{
    api_keys::ApiKeys,
    community::Community,
    identity::Identity,
    rank_card::RankCard,
    saved::{CommunityProfile, RankCardAnswer, ResignationsAnswer, ScorecardAnswer, StaffAnswer},
    staff_activity::StaffActivity,
    staff_overview::StaffOverview,
};
use base::{auth::signed_in::SignedIn, common::web::response::Failure};
use guild_core::user;
use guild_staff::{
    evaluation::weekly_scorecard::{self, MemberInPath},
    team::resignations,
};
use pages_core::dashboard::{
    layout::page_frame,
    shared::{
        answers::route_answers::read_answer,
        figures::measures::PageTab,
        forms::htmx_forms::is_from_htmx,
        page::{
            member_visit::{Visit, render_page},
            page_links::{home_of, link_to},
        },
        writing::translated_texts::{Texts, text, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/general/profile.html";
/// What its tabs and its forms change, for htmx.
const PART: &str = "pages/dashboard/general/_profile_content.html";
const PATH: &str = "/profile";

const STAFF_OVERVIEW: &str = "staff_overview";
const STAFF_ACTIVITY: &str = "staff_activity";
const COMMUNITY: &str = "community_overview";
const RANK_CARD: &str = "rank_card";
const API_KEYS: &str = "api_keys";
const TABS: [&str; 5] = [
    STAFF_OVERVIEW,
    STAFF_ACTIVITY,
    COMMUNITY,
    RANK_CARD,
    API_KEYS,
];

/// After `/profile`: a member's id then a tab, or a tab alone.
#[derive(Default, Deserialize)]
pub struct InPath {
    first: Option<String>,
    second: Option<String>,
}

/// What `pages/dashboard/general/profile.html` shows.
#[derive(Serialize)]
struct ProfilePage {
    /// Neither a staff file nor a profile, for someone else: nothing to show.
    has_failed: bool,
    identity: Identity,
    is_own: bool,
    is_restricted: bool,
    edit_href: String,
    tabs: Vec<PageTab>,
    /// One of the five, by the tab; none for a tab the profile doesn't have.
    staff_overview: Option<StaffOverview>,
    staff_activity: Option<StaffActivity>,
    community: Option<Community>,
    rank_card: Option<RankCard>,
    api_keys: Option<ApiKeys>,
    /// Where the forms are sent.
    here: String,
    text: Texts,
}

pub async fn profile(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let asked = in_path.map(|Path(in_path)| in_path).unwrap_or_default();
    show(&engine, &visit, request, asked, None).await
}

/// `fresh_key`: the API key just made, shown this once.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    InPath { first, second }: InPath,
    fresh_key: Option<&str>,
) -> Result<Response, Failure> {
    // Only a Discord id names someone else: anything else is a tab.
    let (asked_member, asked_tab) = match first {
        Some(first) if is_member_id(&first) => (Some(first), second),
        first => (None, first),
    };
    let id = visit.guild_id();
    let session = &visit.member.session;
    let member_id = asked_member.as_deref().unwrap_or(&session.user_id);
    let is_own = member_id == session.user_id;

    let staff_file = format!("/api/dashboard/users/{member_id}/profile?guildId={id}");
    let (shell, zone, staff) = tokio::join!(
        page_frame::load(engine, &visit.member, PATH),
        visit.timezone(engine),
        visit.ask_bot_at::<StaffAnswer>(&staff_file),
    );
    let Some((shell, _)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    // Not on the staff, or their file is closed to the reader: what the server
    // knows of the member.
    let public = match staff {
        Some(_) => None,
        None => {
            let address = format!("/api/public/profile/{member_id}");
            visit.ask_bot_at::<CommunityProfile>(&address).await
        }
    };
    let staff_member = staff.as_ref().map(|answer| &answer.staff_member);
    let community = staff
        .as_ref()
        .and_then(|answer| answer.public_profile.as_ref())
        .or(public.as_ref());

    let usual = match (&staff, community) {
        (Some(_), _) => STAFF_OVERVIEW,
        (None, Some(_)) => COMMUNITY,
        // One's own rank card needs neither.
        (None, None) => RANK_CARD,
    };
    let active = asked_tab
        .as_deref()
        .and_then(|asked| TABS.into_iter().find(|tab| *tab == asked))
        .unwrap_or(usual);
    let has_keys = is_own
        && staff
            .as_ref()
            .is_some_and(|answer| answer.visibility.api_keys);
    let here = match &asked_member {
        Some(member) => format!("{}{PATH}/{member}", home_of(id)),
        None => format!("{}{PATH}", home_of(id)),
    };
    let tab = |name: &str, label: &str, icon| PageTab {
        label: text(label),
        icon,
        href: if name == STAFF_OVERVIEW {
            here.clone()
        } else {
            format!("{here}/{name}")
        },
        active: name == active,
    };
    let mut tabs = Vec::new();
    if staff.is_some() {
        tabs.push(tab(STAFF_OVERVIEW, "pf_tab_staff_overview", "grid"));
        tabs.push(tab(STAFF_ACTIVITY, "pf_tab_staff_activity", "trending-up"));
    }
    if community.is_some() {
        tabs.push(tab(COMMUNITY, "pf_tab_community", "user"));
    }
    if is_own {
        tabs.push(tab(RANK_CARD, "pf_tab_rank_card", "sparkles"));
    }
    if has_keys {
        tabs.push(tab(API_KEYS, "pf_tab_api_keys", "lock"));
    }

    // The staff file may be held by another server than the one shown.
    let on_staff_server = match staff_member {
        Some(staff) if active == STAFF_ACTIVITY || (active == STAFF_OVERVIEW && is_own) => {
            if staff.guild_id == id {
                Some(visit.member.clone())
            } else {
                let there = visit.member.on_other_server(engine, &staff.guild_id);
                there.await.ok()
            }
        }
        _ => None,
    };
    let staff_overview = match &staff {
        Some(answer) if active == STAFF_OVERVIEW => {
            let resignations = if is_own {
                let answer = match on_staff_server.clone() {
                    Some(member) => {
                        let asked = resignations::read(visit.engine(), member);
                        read_answer::<ResignationsAnswer>(asked).await
                    }
                    None => None,
                };
                Some(answer.map(|answer| answer.resignations).unwrap_or_default())
            } else {
                None
            };
            Some(StaffOverview::of(answer, resignations.as_deref(), &zone))
        }
        _ => None,
    };
    let staff_activity = match &staff {
        Some(answer) if active == STAFF_ACTIVITY => {
            let week = match on_staff_server {
                Some(member) => {
                    let of_member = Path(MemberInPath {
                        user_id: member_id.to_string(),
                    });
                    let asked = weekly_scorecard::read(visit.engine(), member, of_member);
                    read_answer::<ScorecardAnswer>(asked).await
                }
                None => None,
            };
            let week = week.and_then(|answer| answer.scorecard);
            Some(StaffActivity::of(week.as_ref(), &answer.activities, &zone))
        }
        _ => None,
    };
    let rank_card = if active == RANK_CARD && is_own {
        let answer = read_answer::<RankCardAnswer>(user::rank_card::read(
            visit.engine(),
            SignedIn(visit.member.session.clone()),
        ))
        .await;
        Some(RankCard::of(answer))
    } else {
        None
    };

    let page = ProfilePage {
        has_failed: staff.is_none() && community.is_none() && !is_own,
        identity: Identity::of(member_id, staff_member, community, session, is_own),
        is_own,
        is_restricted: staff.as_ref().is_some_and(|answer| answer.is_blacklisted),
        edit_href: link_to(id, "/me"),
        tabs,
        staff_overview,
        staff_activity,
        community: community
            .filter(|_| active == COMMUNITY)
            .map(|profile| Community::of(profile, &zone)),
        rank_card,
        api_keys: staff
            .as_ref()
            .filter(|_| active == API_KEYS && has_keys)
            .map(|answer| {
                ApiKeys::of(
                    &answer.api_keys,
                    &answer.staff_member.guild_id,
                    fresh_key,
                    &zone,
                )
            }),
        here: link_to(id, PATH),
        text: texts(texts::TEXTS),
    };
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PART, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "profile", &page))
}

/// A Discord id, as the Svelte dashboard tells it from a tab.
fn is_member_id(segment: &str) -> bool {
    (17..=19).contains(&segment.len()) && segment.bytes().all(|byte| byte.is_ascii_digit())
}
