//! What makes the site grow, as `SiteVotes.svelte` and `SiteForum.svelte`: the
//! ranking sites where the members vote for the server and the best voters,
//! the categories of the forum and its last messages to moderate.
//!
//! A vote site or a category is edited in a dialog that opens with its address:
//! `?vote=new` or `?vote={id}`, `?forum=new` or `?forum={id}`.
mod forum;
mod forum_category_form;
mod votes;

use runique::chrono_tz::Tz;
use runique::prelude::Serialize;

use crate::saved::{CatalogRole, ForumAnswer, VotesAnswer};
use forum::{Forum, forum};
use votes::{Votes, votes};

/// What `components/site/growth.html` shows.
#[derive(Serialize)]
pub struct Growth {
    /// None for who doesn't manage the site.
    votes: Option<Votes>,
    forum: Forum,
}

/// What the address asks to edit: `new`, or the id of a vote site or of a
/// category.
pub struct Asked<'a> {
    pub vote: Option<&'a str>,
    pub category: Option<&'a str>,
}

/// What the bot answered; `votes` is only asked for who manages the site.
pub struct Answers {
    pub votes: Option<VotesAnswer>,
    pub forum: Option<ForumAnswer>,
    pub roles: Vec<CatalogRole>,
}

/// The growth tab at the address `here`, for a site served at `site_url`.
pub fn growth(
    answers: Answers,
    asked: &Asked,
    may_manage: bool,
    here: &str,
    site_url: &str,
    zone: &Tz,
) -> Growth {
    Growth {
        votes: may_manage.then(|| votes(answers.votes, asked, here)),
        forum: forum(
            answers.forum,
            answers.roles,
            asked,
            may_manage,
            here,
            site_url,
            zone,
        ),
    }
}

/// The orders where an entry goes up, then down; `None` at the end of the list.
type Moves = [Option<String>; 2];

/// The moves of each entry, in the order of `ids`.
fn moves_in<'a>(ids: impl Iterator<Item = &'a str>) -> Vec<Moves> {
    let ids: Vec<&str> = ids.collect();
    (0..ids.len())
        .map(|index| [moved(&ids, index, false), moved(&ids, index, true)])
        .collect()
}

/// The ids in the order where `index` took the place of
/// the one `delta` further.
fn moved(ids: &[&str], index: usize, forward: bool) -> Option<String> {
    let other = if forward {
        index + 1
    } else {
        index.checked_sub(1)?
    };
    if other >= ids.len() {
        return None;
    }
    let mut ordered = ids.to_vec();
    ordered.swap(index, other);
    Some(ordered.join(","))
}
