//! Who entered a contest, in a window over the list: `?participants={id}`, with the
//! `named` looked for and the `most` lines to show.
use runique::prelude::*;

use super::{
    PATH,
    saved::{Contest, Members, Profile},
};
use dashboard_frame::{
    people::shown_members::{MemberFiles, ShownMember},
    visit::member_visit::Visit,
};
use guild_giveaways::draws;
use tools::{
    answers::route_answers::{path_with, read_answer},
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

/// How many are shown at first, and added each time.
const SHOWN_AT_ONCE: usize = 50;

#[derive(Default, Deserialize)]
pub struct EntrantsAsked {
    participants: Option<String>,
    named: Option<String>,
    most: Option<usize>,
}

/// As `components/giveaways/entrants.html` takes it.
#[derive(Serialize)]
pub struct EntrantsWindow {
    contest_id: String,
    title: String,
    prize: String,
    /// `None` when they can't be read.
    entrants: Option<Entrants>,
}

#[derive(Serialize)]
struct Entrants {
    /// There is someone to look for.
    is_searched: bool,
    search: String,
    most: usize,
    shown: Vec<ShownMember>,
    /// The address that shows more of them; `None` when all are there.
    more: Option<String>,
    /// Kept out of every contest of the server.
    blocked: Vec<ShownMember>,
}

impl EntrantsAsked {
    /// The contest asked for with its prize; `None` once it is gone.
    pub fn contest(&self, contests: &[Contest]) -> Option<(String, String)> {
        let id = self.participants.as_deref()?;
        let contest = contests.iter().find(|contest| contest.id == id)?;
        Some((contest.id.clone(), contest.prize.clone()))
    }

    pub async fn window(
        &self,
        visit: &Visit,
        files: &MemberFiles<'_>,
        (contest_id, prize): (String, String),
    ) -> EntrantsWindow {
        let members = read_answer::<Members>(async {
            let named = path_with("giveaway_id", &contest_id)?;
            draws::list_entrants(visit.engine(), visit.member.clone(), named).await
        });
        let members = members.await;
        let title = members.as_ref().map(|members| {
            let count = members.participants.len().to_string();
            text_with("giv_part_title", &[("count", &count)])
        });
        let here = link_to(
            visit.guild_id(),
            &format!("{PATH}?participants={contest_id}"),
        );
        EntrantsWindow {
            title: title.unwrap_or_else(|| text("giv_part_open")),
            entrants: members.map(|members| self.among(&members, files, &here)),
            contest_id,
            prize,
        }
    }

    fn among(&self, members: &Members, files: &MemberFiles<'_>, here: &str) -> Entrants {
        let show = |member: &Profile| {
            let (name, picture) = (Some(member.display_name.as_str()), &member.avatar_url);
            files.show(&member.user_id, name, picture.as_deref())
        };
        let search = self.named.as_deref().unwrap_or_default().trim();
        let wanted = search.to_lowercase();
        let entered = &members.participants;
        let matching: Vec<&Profile> = entered
            .iter()
            .filter(|member| wanted.is_empty() || is_named(member, &wanted))
            .collect();
        let most = Ord::max(self.most.unwrap_or(0), SHOWN_AT_ONCE);
        Entrants {
            is_searched: !entered.is_empty(),
            search: search.to_string(),
            most,
            more: (matching.len() > most).then(|| {
                let next = most.saturating_add(SHOWN_AT_ONCE);
                let named = runique::urlencoding::encode(search);
                format!("{here}&most={next}&named={named}")
            }),
            shown: matching.into_iter().take(most).map(show).collect(),
            blocked: members.blocked.iter().map(show).collect(),
        }
    }
}

/// Whether what is known of the member holds `wanted`, in small letters.
fn is_named(member: &Profile, wanted: &str) -> bool {
    let account = member.username.as_deref().unwrap_or_default();
    let known = format!("{} {account} {}", member.display_name, member.user_id);
    known.to_lowercase().contains(wanted)
}
