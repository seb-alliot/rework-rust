//! The reviews one by one.
use runique::prelude::*;

use super::{
    PATH, RATINGS,
    asked::{Links, SORTS},
    bot_answers::{Found, Person, Review, StaffTotals},
    figures::tone_of,
};
use tools::{
    forms::form_choices::{Select, SelectOption},
    page::page_links::link_to,
    writing::translated_texts::{ago, number, text, text_with},
};

#[derive(Serialize)]
pub(super) struct Feed {
    query: String,
    selects: Vec<Select>,
    /// What the form of the filters keeps of the rest of the address.
    kept: Vec<(&'static str, String)>,
    pub(super) count: String,
    /// The address without the filters, when there are some.
    reset: Option<String>,
    /// `None` when the bot doesn't answer.
    reviews: Option<Vec<ReviewRow>>,
    pub(super) previous: Option<String>,
    next: Option<String>,
    pub(super) page: u32,
}

#[derive(Serialize)]
struct ReviewRow {
    /// Where its removal is sent, or asked for.
    removal: String,
    rating: i64,
    tone: &'static str,
    label: String,
    author: String,
    author_file: Option<String>,
    avatar_url: Option<String>,
    staff: Option<String>,
    staff_file: Option<String>,
    age: String,
    comment: Option<String>,
    ticket: String,
}

impl Links<'_> {
    pub(super) fn feed(&self, staff: &[StaffTotals], found: Option<Found>) -> Feed {
        let asked = self.asked;
        let page = asked.page();
        let total = found.as_ref().map_or(0, |found| found.total);
        let has_more = found.as_ref().is_some_and(|found| found.has_more);
        let other_page = |page: u32| self.to_reviews(|asked| asked.page = page.to_string());
        Feed {
            query: asked.q.clone(),
            selects: self.selects(staff),
            kept: vec![
                ("days", asked.days.clone()),
                ("compare", asked.compare.clone()),
                ("metric", asked.metric.clone()),
            ],
            count: text_with("e1_tickets_sat_reviews_count", &[("count", &number(total))]),
            reset: asked.is_filtered().then(|| {
                self.to_reviews(|asked| {
                    for filter in [
                        &mut asked.q,
                        &mut asked.comments,
                        &mut asked.rating,
                        &mut asked.staff,
                    ] {
                        filter.clear();
                    }
                })
            }),
            reviews: found.map(|found| {
                found
                    .reviews
                    .into_iter()
                    .map(|review| ReviewRow::of(review, self))
                    .collect()
            }),
            previous: (page > 1).then(|| other_page(page - 1)),
            next: has_more.then(|| other_page(page + 1)),
            page,
        }
    }

    pub(super) fn file_of(&self, id: &str) -> Option<String> {
        self.files?.show(id, None, None).file
    }

    fn selects(&self, staff: &[StaffTotals]) -> Vec<Select> {
        let option = |value: &str, label: String, picked: &str| SelectOption {
            value: value.to_string(),
            label,
            picked: value == picked,
        };
        let asked = self.asked;
        let ratings = RATINGS.iter().map(|(rating, label)| {
            let label = format!("{rating} / 5 · {}", text(label));
            option(rating, label, &asked.rating)
        });
        let people = staff.iter().map(|staff| {
            let name = name_of(staff.staff.as_ref(), &staff.staff_id);
            option(&staff.staff_id, name, &asked.staff)
        });
        vec![
            Select {
                name: "comments",
                label: text("tks2_filter_aria"),
                options: vec![
                    option("", text("tks2_filter_all"), &asked.comments),
                    option("with", text("tks2_with_comment"), &asked.comments),
                ],
            },
            Select {
                name: "rating",
                label: text("tks2_rating_aria"),
                options: std::iter::once(option("", text("tks2_rating_all"), &asked.rating))
                    .chain(ratings)
                    .collect(),
            },
            Select {
                name: "staff",
                label: text("tks2_staff_aria"),
                options: std::iter::once(option("", text("tks2_staff_all"), &asked.staff))
                    .chain(people)
                    .collect(),
            },
            Select {
                name: "sort",
                label: text("tks2_sort_aria"),
                options: SORTS
                    .iter()
                    .map(|(sort, label)| option(sort, text(label), &asked.sort))
                    .collect(),
            },
        ]
    }
}

impl ReviewRow {
    pub(super) fn of(review: Review, links: &Links) -> Self {
        Self {
            removal: link_to(
                links.guild_id,
                &format!(
                    "{PATH}/{}/{}",
                    runique::urlencoding::encode(&review.id),
                    if links.deletes {
                        "delete"
                    } else {
                        "ask-deletion"
                    }
                ),
            ),
            author_file: review.user_id.as_deref().and_then(|id| links.file_of(id)),
            staff_file: review.staff_id.as_deref().and_then(|id| links.file_of(id)),
            rating: review.rating,
            tone: tone_of(review.rating as f64),
            label: name_of_rating(review.rating),
            author: match &review.user_id {
                Some(id) => name_of(review.user.as_ref(), id),
                None => text("e1_tickets_anonymous"),
            },
            avatar_url: review.user.and_then(|person| person.avatar_url),
            staff: review
                .staff_id
                .map(|id| name_of(review.staff.as_ref(), &id)),
            age: ago(&review.created_at),
            comment: review.comment.filter(|comment| !comment.is_empty()),
            ticket: link_to(
                links.guild_id,
                &format!(
                    "/tickets?ticket={}",
                    runique::urlencoding::encode(&review.ticket_id)
                ),
            ),
        }
    }
}

pub(super) fn name_of_rating(rating: i64) -> String {
    let rating = rating.to_string();
    RATINGS
        .iter()
        .find(|(value, _)| *value == rating)
        .map(|(_, label)| text(label))
        .unwrap_or_default()
}

pub(super) fn name_of(person: Option<&Person>, id: &str) -> String {
    person
        .and_then(|person| person.display_name.as_ref().or(person.username.as_ref()))
        .filter(|name| !name.is_empty())
        .cloned()
        .unwrap_or_else(|| text_with("e1_tickets_sat_user_fallback", &[("userId", id)]))
}
