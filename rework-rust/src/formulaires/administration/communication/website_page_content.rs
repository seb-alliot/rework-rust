//! `POST /admin/feature-pages/save` and `/admin/feature-pages/{page_id}/save`: a page of
//! Kotbo's website as the editor sends it, in both languages
//! (`administration::communication::feature_pages`).
use form_shared::page_form::{
    Field, List,
    Sent::{Lines, Number, Toggle, Words, WordsIfAny},
    page_form,
};

const SECTION: &[Field] = &[("h2", Words), ("body", Words), ("points", Lines)];
const QUESTION: &[Field] = &[("q", Words), ("a", Words)];

/// As many as a page keeps.
const fn sections(name: &'static str) -> List {
    List {
        name,
        most: 12,
        fields: SECTION,
        lists: &[],
    }
}

const fn questions(name: &'static str) -> List {
    List {
        name,
        most: 15,
        fields: QUESTION,
        lists: &[],
    }
}

page_form!(
    /// `modules` holds names apart by commas. `published`: what the button sends.
    WebsitePageContent,
    "website_page",
    &[
        ("key", WordsIfAny),
        ("slug.fr", Words),
        ("slug.en", Words),
        ("modules", Words),
        ("position", Number),
        ("published", Toggle),
        ("content.fr.name", Words),
        ("content.fr.title", Words),
        ("content.fr.description", Words),
        ("content.fr.h1", Words),
        ("content.fr.lead", Words),
        ("content.en.name", Words),
        ("content.en.title", Words),
        ("content.en.description", Words),
        ("content.en.h1", Words),
        ("content.en.lead", Words),
    ],
    &[
        sections("content.fr.sections"),
        questions("content.fr.faq"),
        sections("content.en.sections"),
        questions("content.en.faq"),
    ],
);
