//! `/dashboard/{guild_id}/security/filters/nicknames`: the nicknames the bot
//! replaces, the banned words, and who escapes them.
mod texts;
mod writes;

use runique::{
    axum::extract::rejection::PathRejection, http::request::Request as Page, prelude::*,
};

pub use writes::{add_word, change_settings, change_word};

use super::answers::blank;
use super::filter_tabs::{FILTERS, filter_page, filter_tabs};
use crate::common::response::Failure;
use crate::formulaires::nicknames::{AllowedNickname, BannedWord, BannedWordSwitch, ExemptMember};
use crate::guild::access::Own;
use crate::guild::automod::banned_words;
use crate::guild::automod::nickname_moderation;
use crate::guild::language;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::{
    layout::page_frame,
    shared::{
        form_choices,
        htmx_forms::is_from_htmx,
        measures::{CountedTab, PageTab},
        member_visit::{Visit, render_page},
        page_links::link_to,
        shown_members::{MemberFiles, ShownMember},
        translated_texts::{Texts, number, text, text_with, texts},
    },
};

const TEMPLATE: &str = "pages/dashboard/security/nickname_moderation.html";
/// The parts of the page its buttons change.
const PARTS: &str = "pages/dashboard/security/_nickname_parts.html";
const TAB: &str = "nicknames";
const MODULE: &str = "nickname_moderation";
/// The most the bot names at once.
const NAMED_AT_ONCE: usize = 100;

/// The kinds of words the bot knows, with their label and their color.
const CATEGORIES: [(&str, &str, &str); 7] = [
    ("custom", "nm_cat_custom", "primary"),
    ("racism", "nm_cat_racism", "danger"),
    ("threat", "nm_cat_threat", "threat"),
    ("sexual", "nm_cat_sexual", "sexual"),
    ("lgbtphobia", "nm_cat_lgbtphobia", "lgbtphobia"),
    ("hate", "nm_cat_hate", "danger"),
    ("insult", "nm_cat_insult", "warning"),
];

#[derive(Deserialize)]
pub struct InPath {
    list: Option<String>,
}

/// `/nickname-moderation`
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Config {
    enabled: bool,
    whitelist: Vec<String>,
    bypass: Vec<String>,
    on_join: bool,
    on_update: bool,
    check_invisible: bool,
    check_global: bool,
    check_custom: bool,
    discord_auto_mod_sync: bool,
}

/// `/banned-words`
#[derive(Deserialize)]
struct Words {
    global: Vec<Word>,
    custom: Vec<Word>,
}

#[derive(Deserialize)]
struct Word {
    id: String,
    word: String,
    category: String,
    enabled: bool,
}

/// `/language`, the one of the bot on the server.
#[derive(Deserialize)]
struct Language {
    locale: String,
}

/// What `pages/dashboard/security/nickname_moderation.html` shows.
#[derive(Serialize)]
struct NicknamesPage {
    is_off: bool,
    modules: String,
    tabs: Vec<PageTab>,
    may_manage: bool,
    /// Where the page writes, after what follows it.
    here: String,
    /// What is said after the address of a setting: the words shown.
    from: &'static str,
    /// `None` when the bot doesn't answer.
    content: Option<Content>,
    text: Texts,
}

#[derive(Serialize)]
struct Content {
    /// The module is on, but the bot checks nothing.
    is_paused: bool,
    /// What replaces a nickname, in the bot's language.
    replaced_by: &'static str,
    moments: Checks,
    refusals: Checks,
    discord_rule: Switch,
    words: WordList,
    allowed: Vec<Allowed>,
    exempt: Vec<ShownMember>,
}

/// Switches of which one at least has to be on.
#[derive(Serialize)]
struct Checks {
    title: String,
    switches: Vec<Switch>,
    warning: Option<String>,
}

#[derive(Serialize)]
struct Switch {
    /// As the bot names it.
    name: &'static str,
    label: String,
    is_on: bool,
}

#[derive(Serialize)]
struct WordList {
    tabs: Vec<CountedTab>,
    /// The words of the server, else those of every server.
    is_own: bool,
    /// The switch to turn on for these words to count, when it is off.
    off_switch: Option<&'static str>,
    off_text: String,
    words: Vec<ShownWord>,
    count: String,
}

#[derive(Serialize)]
struct ShownWord {
    id: String,
    word: String,
    category: String,
    tone: &'static str,
    is_on: bool,
    remove: String,
    removed: String,
}

#[derive(Serialize)]
struct Allowed {
    name: String,
    remove: String,
    removed: String,
}

pub async fn nickname_moderation(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let list = in_path.ok().and_then(|Path(InPath { list })| list);
    let is_own = match list.as_deref() {
        None => true,
        Some("global") => false,
        Some(_) => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    show(&engine, &visit, request, is_own, Sent::default()).await
}

/// A form refused, with its errors.
#[derive(Default)]
struct Sent {
    word: Option<BannedWord>,
}

impl Sent {
    fn word(form: BannedWord) -> Self {
        Self { word: Some(form) }
    }
}

/// The page, or its parts for htmx. `is_own`: it shows the words of the server.
async fn show(
    engine: &AEngine,
    visit: &Visit,
    mut request: Page,
    is_own: bool,
    sent: Sent,
) -> Result<Response, Failure> {
    let (shell, config, words, language) = tokio::join!(
        page_frame::load(engine, &visit.member, FILTERS),
        read_answer::<Config>(nickname_moderation::read(
            visit.engine(),
            visit.member.clone()
        )),
        read_answer::<Words>(banned_words::read(
            visit.engine(),
            Own(visit.member.clone())
        )),
        read_answer::<Language>(language::read(visit.engine(), visit.member.clone())),
    );
    let Some((shell, state)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let is_off = state.is_off(MODULE);
    let content = match config.zip(words).filter(|_| !is_off) {
        Some((config, words)) => {
            let files = MemberFiles::of(visit, &state);
            Some(Content {
                exempt: exempt(visit, &config.bypass, &files).await,
                ..Content::of(config, words, language, id, is_own)
            })
        }
        None => None,
    };
    let page = NicknamesPage {
        is_off,
        modules: link_to(id, "/modules"),
        tabs: filter_tabs(id, TAB),
        may_manage: visit.member.access.can_manage_settings() || state.may_configure(MODULE),
        here: filter_page(id, TAB),
        from: if is_own { "" } else { "?from=global" },
        content,
        text: texts(texts::TEXTS),
    };
    let word = sent
        .word
        .unwrap_or_else(|| blank(&request, BannedWord::NAME));
    let switch: BannedWordSwitch = blank(&request, BannedWordSwitch::NAME);
    let nickname: AllowedNickname = blank(&request, AllowedNickname::NAME);
    let member: ExemptMember = blank(&request, ExemptMember::NAME);
    request.context.insert("new_word", &word);
    request.context.insert("word_switch", &switch);
    request.context.insert("new_nickname", &nickname);
    request.context.insert("new_member", &member);
    let (template, shell) = if is_from_htmx(&request.headers) {
        (PARTS, None)
    } else {
        (TEMPLATE, Some(&shell))
    };
    Ok(render_page(request, template, shell, "nicknames", &page))
}

/// The members the bot leaves alone; those it can't name keep their id.
async fn exempt(visit: &Visit, ids: &[String], files: &MemberFiles<'_>) -> Vec<ShownMember> {
    let mut shown = Vec::with_capacity(ids.len());
    for ids in ids.chunks(NAMED_AT_ONCE) {
        let asked: Vec<&str> = ids.iter().map(String::as_str).collect();
        let known = form_choices::members(visit, &asked).await;
        shown.extend(ids.iter().map(|id| {
            let member = known.get(id);
            files.show(
                id,
                member.map(|member| member.display_name.as_str()),
                member.and_then(|member| member.avatar_url.as_deref()),
            )
        }));
    }
    shown
}

impl Content {
    fn of(
        config: Config,
        words: Words,
        language: Option<Language>,
        guild_id: &str,
        is_own: bool,
    ) -> Self {
        let speaks_french = language.map_or_else(
            || runique::translation::current_lang().code() == "fr",
            |language| language.locale == "fr",
        );
        Self {
            is_paused: !config.enabled,
            replaced_by: if speaks_french {
                "pseudo non conforme | automod"
            } else {
                "non-compliant nickname | automod"
            },
            moments: Checks::of(
                "nm_group_when",
                [
                    ("onJoin", "nm_watch_join", config.on_join),
                    ("onUpdate", "nm_watch_update", config.on_update),
                ],
                config.enabled.then_some("nm_warn_never"),
            ),
            refusals: Checks::of(
                "nm_group_what",
                [
                    (
                        "checkInvisible",
                        "nm_watch_invisible",
                        config.check_invisible,
                    ),
                    ("checkGlobal", "nm_watch_global", config.check_global),
                    ("checkCustom", "nm_watch_custom", config.check_custom),
                ],
                config.enabled.then_some("nm_warn_nothing"),
            ),
            discord_rule: Switch::of((
                "discordAutoModSync",
                "nm_discord_automod",
                config.discord_auto_mod_sync,
            )),
            words: WordList::of(words, &config, guild_id, is_own),
            allowed: config.whitelist.into_iter().map(Allowed::of).collect(),
            exempt: Vec::new(),
        }
    }
}

impl Checks {
    /// `warning`: what to say when every one is off.
    fn of<const COUNT: usize>(
        title: &str,
        switches: [(&'static str, &str, bool); COUNT],
        warning: Option<&str>,
    ) -> Self {
        let switches: Vec<Switch> = switches.into_iter().map(Switch::of).collect();
        Self {
            title: text(title),
            warning: warning
                .filter(|_| switches.iter().all(|switch| !switch.is_on))
                .map(text),
            switches,
        }
    }
}

impl Switch {
    fn of((name, label, is_on): (&'static str, &str, bool)) -> Self {
        Self {
            name,
            label: text(label),
            is_on,
        }
    }
}

impl WordList {
    fn of(words: Words, config: &Config, guild_id: &str, is_own: bool) -> Self {
        let tab = |tab: &str, label: &str, icon, words: &[Word], active| CountedTab {
            label: text(label),
            icon,
            href: filter_page(guild_id, &format!("{TAB}{tab}")),
            active,
            count: Some(number(words.len() as i64)),
        };
        let tabs = vec![
            tab("", "nm_tab_custom_label", "user", &words.custom, is_own),
            tab(
                "/global",
                "nm_tab_global_label",
                "globe",
                &words.global,
                !is_own,
            ),
        ];
        let (shown, switch, is_on, off_text, count) = if is_own {
            (
                words.custom,
                "checkCustom",
                config.check_custom,
                "nm_custom_disabled",
                "nm_custom_count",
            )
        } else {
            (
                words.global,
                "checkGlobal",
                config.check_global,
                "nm_global_disabled",
                "nm_global_count",
            )
        };
        Self {
            tabs,
            is_own,
            off_switch: (!is_on).then_some(switch),
            off_text: text(off_text),
            count: text_with(count, &[("count", &number(shown.len() as i64))]),
            words: shown.into_iter().map(ShownWord::of).collect(),
        }
    }
}

impl ShownWord {
    fn of(word: Word) -> Self {
        let (_, category, tone) = CATEGORIES
            .into_iter()
            .find(|(category, ..)| *category == word.category)
            .unwrap_or(CATEGORIES[0]);
        let with_word = |name| text_with(name, &[("word", &word.word)]);
        Self {
            category: text(category),
            tone,
            is_on: word.enabled,
            remove: with_word("nm_delete_word"),
            removed: with_word("nm_word_deleted"),
            id: word.id,
            word: word.word,
        }
    }
}

impl Allowed {
    fn of(name: String) -> Self {
        let with_item = |text| text_with(text, &[("item", &name)]);
        Self {
            remove: with_item("nm_remove_item"),
            removed: with_item("nm_nick_removed"),
            name,
        }
    }
}
