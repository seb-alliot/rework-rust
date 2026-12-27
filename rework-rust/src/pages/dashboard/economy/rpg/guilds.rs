//! The guilds the players founded, put right without starting them all over.
use runique::prelude::*;

use super::Known;
use dashboard_frame::visit::member_visit::Visit;
use guild_economy::people::guilds;
use tools::{
    answers::route_answers::read_answer,
    discord::{
        discord_text::{Piece, pieces},
        emojis::Emojis,
    },
    page::page_links::link_to,
    writing::translated_texts::{number, text_with},
};

/// `/economy/guilds`, as the bot answers it, the best first.
#[derive(Deserialize)]
struct Answer {
    guilds: Vec<Guild>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Guild {
    id: String,
    name: String,
    description: Option<String>,
    emoji: String,
    owner_id: String,
    owner_name: String,
    level: i64,
    xp: i64,
    treasury: i64,
    capacity: i64,
    members: Vec<Member>,
    buildings: Vec<Building>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Member {
    user_id: String,
    display_name: String,
    level: i64,
    xp: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Building {
    name: String,
    emoji: String,
    level: i64,
    max_level: i64,
    effect: Option<String>,
}

#[derive(Serialize)]
pub struct GuildsTab<'a> {
    search: &'a str,
    guilds: Vec<Card<'a>>,
    form: Option<Form<'a>>,
}

#[derive(Serialize)]
struct Card<'a> {
    id: &'a str,
    name: &'a str,
    emoji: Vec<Piece>,
    facts: Vec<String>,
    owner: &'a str,
    description: &'a str,
    members: Vec<Row<'a>>,
    buildings: Vec<Built<'a>>,
    edit: String,
    dissolves: Dissolves,
}

#[derive(Serialize)]
struct Row<'a> {
    name: &'a str,
    /// `None` for who can't see it.
    file: Option<String>,
    progress: String,
    is_owner: bool,
    kicks: String,
    question: String,
}

#[derive(Serialize)]
struct Built<'a> {
    emoji: Vec<Piece>,
    name: &'a str,
    level: String,
    effect: Option<&'a str>,
}

#[derive(Serialize)]
struct Dissolves {
    address: String,
    question: String,
    explains: String,
    word_label: String,
    /// The name of the guild, to write first.
    pattern: String,
}

#[derive(Serialize)]
struct Form<'a> {
    saves: String,
    name: &'a str,
    emoji: &'a str,
    description: &'a str,
    treasury: i64,
    treasury_label: String,
    owners: Vec<Owner<'a>>,
    emojis: Emojis,
}

/// What this tab reads.
pub struct Read(Vec<Guild>);

impl Read {
    pub async fn of(visit: &Visit) -> Option<Self> {
        let answer = read_answer::<Answer>(guilds::read(visit.engine(), visit.member.clone()));
        answer.await.map(|answer| Self(answer.guilds))
    }
}

impl<'a> GuildsTab<'a> {
    pub fn of(Read(guilds): &'a Read, known: &Known<'a>) -> Self {
        let search = known.asked.q.as_deref().unwrap_or_default().trim();
        let looked_for = search.to_lowercase();
        let edited = known
            .asked
            .edit
            .as_deref()
            .filter(|_| known.may_manage)
            .and_then(|id| guilds.iter().find(|guild| guild.id == id));
        Self {
            form: edited.map(|guild| Form::of(guild, known)),
            guilds: guilds
                .iter()
                .filter(|guild| guild.name.to_lowercase().contains(&looked_for))
                .map(|guild| Card::of(guild, known))
                .collect(),
            search,
        }
    }
}

/// As a `SelectOption`.
#[derive(Serialize)]
struct Owner<'a> {
    value: &'a str,
    label: &'a str,
    picked: bool,
}

impl<'a> Card<'a> {
    fn of(guild: &'a Guild, known: &Known) -> Self {
        let address = format!("{}/guilds/{}", known.home, guild.id);
        let members = guild.members.len().to_string();
        let treasury = number(guild.treasury);
        Self {
            id: &guild.id,
            name: &guild.name,
            emoji: pieces(&guild.emoji),
            facts: vec![
                text_with(
                    "eco_guilds_level",
                    &[
                        ("level", &guild.level.to_string()),
                        ("xp", &number(guild.xp)),
                    ],
                ),
                text_with(
                    "eco_guilds_members",
                    &[
                        ("count", &members),
                        ("capacity", &guild.capacity.to_string()),
                    ],
                ),
                text_with(
                    "eco_guilds_treasury",
                    &[
                        ("amount", &treasury),
                        ("currency", &known.config.currency_name),
                    ],
                ),
            ],
            owner: &guild.owner_name,
            description: guild.description.as_deref().unwrap_or_default(),
            members: guild
                .members
                .iter()
                .map(|member| Row::of(member, guild, &address, known))
                .collect(),
            buildings: guild.buildings.iter().map(Built::of).collect(),
            edit: known.opens(&guild.id),
            dissolves: Dissolves {
                address: format!("{address}/dissolve"),
                question: text_with("eco_guilds_dissolve_confirm", &[("name", &guild.name)]),
                explains: text_with(
                    "eco_guilds_dissolve_confirm_desc",
                    &[("members", &members), ("treasury", &treasury)],
                ),
                word_label: text_with("eco_reset_confirm_label", &[("word", &guild.name)]),
                pattern: escaped_pattern(&guild.name),
            },
        }
    }
}

impl<'a> Row<'a> {
    fn of(member: &'a Member, guild: &Guild, address: &str, known: &Known) -> Self {
        Self {
            name: &member.display_name,
            file: known.shows_files.then(|| {
                let file = format!("/members/{}", member.user_id);
                link_to(known.visit.guild_id(), &file)
            }),
            progress: text_with(
                "eco_player_level_xp",
                &[
                    ("level", &member.level.to_string()),
                    ("xp", &number(member.xp)),
                ],
            ),
            is_owner: member.user_id == guild.owner_id,
            kicks: format!("{address}/members/{}/remove", member.user_id),
            question: text_with(
                "eco_guilds_kick_confirm",
                &[("name", &member.display_name), ("guild", &guild.name)],
            ),
        }
    }
}

impl<'a> Built<'a> {
    fn of(building: &'a Building) -> Self {
        Self {
            emoji: pieces(&building.emoji),
            name: &building.name,
            level: text_with(
                "eco_guilds_building_level",
                &[
                    ("level", &building.level.to_string()),
                    ("max", &building.max_level.to_string()),
                ],
            ),
            effect: building.effect.as_deref(),
        }
    }
}

impl<'a> Form<'a> {
    fn of(guild: &'a Guild, known: &Known) -> Self {
        Self {
            saves: format!("{}/guilds/{}/save", known.home, guild.id),
            name: &guild.name,
            emoji: &guild.emoji,
            description: guild.description.as_deref().unwrap_or_default(),
            treasury: guild.treasury,
            treasury_label: text_with(
                "eco_guilds_field_treasury",
                &[("currency", &known.config.currency_name)],
            ),
            owners: guild
                .members
                .iter()
                .map(|member| Owner {
                    value: &member.user_id,
                    label: &member.display_name,
                    picked: member.user_id == guild.owner_id,
                })
                .collect(),
            emojis: Emojis::of(known.visit.guild_id()),
        }
    }
}

/// A `pattern` that takes `word` as it is written, with spaces around it.
fn escaped_pattern(word: &str) -> String {
    let mut pattern = r"\s*".to_owned();
    for letter in word.trim().chars() {
        if r"\^$.*+?()[]{}|/".contains(letter) {
            pattern.push('\\');
        }
        pattern.push(letter);
    }
    pattern.push_str(r"\s*");
    pattern
}
