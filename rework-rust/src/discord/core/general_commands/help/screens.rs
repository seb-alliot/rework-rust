//! What the help shows.
use runique::prelude::Lang;

use base_discord::{
    requests::messages::{
        Message,
        components::{Button, Component, Style},
        menus::{Asked, Choice as MenuChoice, Menu},
    },
    server_content::emojis::{Emojis, PartialEmoji},
};
use base_writing::sent_values::shortened;
use discord_shared::{
    language::{said, said_with},
    screens::{lists::joined_within, panels::PRIMARY},
};

use super::{
    CATEGORY_MENU, COMMAND_MENU, HOME, NEXT, PREVIOUS, SEARCH,
    catalog::{COMMANDS, Category, Choice, Command, GROUP, SUBCOMMAND},
};

/// What the value of a menu starts with.
pub const CATEGORY: &str = "cat:";
pub const COMMAND: &str = "cmd:";

const SUPPORT_SERVER: &str = "https://discord.gg/Anh9ed9WRz";

/// Discord takes four thousand characters in a whole message.
const LONGEST_LIST: usize = 3500;
const LONGEST_SYNTAX: usize = 1200;
const LONGEST_OPTIONS: usize = 1800;
const LONGEST_CHOICE: usize = 100;
const MOST_CHOICES: usize = 25;

pub struct Screens {
    pub lang: Lang,
    pub emojis: Emojis,
}

impl Screens {
    pub fn home(&self) -> Message {
        let mut parts = vec![
            Component::text(self.said("home_welcome")),
            Component::separator(true),
        ];
        parts.extend(Category::ALL.map(|category| {
            let emoji = self.emojis.draw(category.emoji());
            let (label, about) = (self.label(category), self.about(category));
            let count = category.commands().len();
            Component::text(format!("{emoji} **{label}** ({count})\n{about}"))
        }));
        let title = format!("{} {}", self.emojis.draw(":info:"), self.said("home_title"));
        let logo = self.emojis.draw(":kotbo:");
        let count = self.counted("commands_available", COMMANDS.len());
        let support = Button::link(SUPPORT_SERVER, self.said("btn_support"));
        Message::components(vec![
            container(PRIMARY, title, parts, &format!("{logo} {count}")),
            self.category_menu(None),
            Component::buttons(vec![self.search_button(), support]),
        ])
    }

    pub fn category(&self, category: Category) -> Message {
        let commands = category.commands();
        let list = if commands.is_empty() {
            self.said("no_commands_in_category")
        } else {
            let arrow = self.emojis.draw(":arrow:");
            let lines = commands
                .iter()
                .map(|command| format!("{arrow} `/{}` - {}", command.name, command.description));
            self.joined(&Vec::from_iter(lines), LONGEST_LIST)
        };
        let parts = vec![
            Component::text(format!("*{}*", self.about(category))),
            Component::separator(true),
            Component::text(list),
        ];
        let title = format!(
            "{} {}",
            self.emojis.draw(category.emoji()),
            self.label(category)
        );
        let footer = self.counted("commands_in_category", commands.len());
        let mut shown = vec![
            container(category.color(), title, parts, &footer),
            self.category_menu(Some(category)),
        ];
        if !commands.is_empty() {
            shown.push(self.command_menu(&commands, None));
        }
        shown.push(Component::buttons(vec![
            self.home_button(),
            self.search_button(),
        ]));
        Message::components(shown)
    }

    pub fn command(&self, command: &Command) -> Message {
        let category = command.category();
        let commands = category.commands();
        let count = commands.len();
        let place = commands.iter().position(|one| one.name == command.name);
        let place = place.unwrap_or(0);
        let previous = commands[(place + count - 1) % count];
        let next = commands[(place + 1) % count];

        let draw = |emoji| self.emojis.draw(emoji);
        let about = Some(&command.description).filter(|about| !about.is_empty());
        let about = about.map_or_else(|| self.said("no_description"), String::clone);
        let permissions = command.permissions();
        let permissions = if permissions.is_empty() {
            self.said("perm_everyone")
        } else {
            let names = permissions.iter().map(|name| format!("`{name}`"));
            Vec::from_iter(names).join(", ")
        };
        let who = format!(
            "**{} {}** · {}\n**{} {}** · {permissions}",
            draw(":arrow:"),
            self.said("label_category"),
            self.label(category),
            draw(":lock:"),
            self.said("label_permissions"),
        );
        let syntax = self.joined(&command.syntax(), LONGEST_SYNTAX);
        let parts = vec![
            Component::text(about),
            Component::separator(true),
            Component::text(who),
            Component::text(format!(
                "**{} {}**\n{syntax}",
                draw(":info:"),
                self.said("label_syntax")
            )),
            Component::text(format!(
                "**{} {}**\n{}",
                draw(":settings:"),
                self.said("label_options"),
                self.options(command)
            )),
        ];
        let title = format!("{} /{}", draw(category.emoji()), command.name);
        // The text already says that it is small.
        let footer = self.said("footer_detail");
        let footer = footer.trim_start_matches("-# ");
        let turn = |to: &Command, by: &str, emoji: &str| {
            let id = format!("{by}{}:{}", category.key(), to.name);
            Button::new(Style::Secondary, id, format!("/{}", to.name)).with_emoji(emoji)
        };
        Message::components(vec![
            container(category.color(), title, parts, footer),
            self.category_menu(Some(category)),
            self.command_menu(&commands, Some(command)),
            Component::buttons(vec![
                turn(previous, PREVIOUS, "◀️"),
                self.home_button(),
                self.search_button(),
                turn(next, NEXT, "▶️"),
            ]),
        ])
    }

    /// The options of `command`, under the subcommand that takes them.
    fn options(&self, command: &Command) -> String {
        if command.options.is_empty() {
            return self.said("opt_none");
        }
        let arrow = self.emojis.draw(":arrow:");
        let mut lines = Vec::new();
        for choice in &command.options {
            match choice.kind {
                SUBCOMMAND => {
                    lines.push(format!("{arrow} {}", self.path(choice, "opt_subcommand")));
                    let options = choice.options.iter();
                    lines.extend(options.map(|option| format!("  └ {}", self.option(option))));
                }
                GROUP => {
                    lines.push(format!("{arrow} {}", self.path(choice, "opt_group")));
                    for inner in &choice.options {
                        lines.push(format!("  ├ {}", self.path(inner, "opt_subcommand")));
                        let options = inner.options.iter();
                        let options =
                            options.map(|option| format!("  │  └ {}", self.option(option)));
                        lines.extend(options);
                    }
                }
                _ => {
                    let about = Some(&choice.description).filter(|about| !about.is_empty());
                    let about = about.map_or_else(|| self.said("no_description"), String::clone);
                    let kind = self.kind(choice);
                    lines.push(format!("{arrow} `{}` {kind}\n  └ {about}", choice.name));
                }
            }
        }
        shortened(&lines.join("\n"), LONGEST_OPTIONS)
    }

    fn path(&self, choice: &Choice, kind: &str) -> String {
        let kind = self.said(kind);
        format!("**{kind}** `{}` - *{}*", choice.name, choice.description)
    }

    fn option(&self, option: &Choice) -> String {
        let kind = self.kind(option);
        format!("`{}` {kind} - {}", option.name, option.description)
    }

    /// What an option takes, and whether it must be there.
    fn kind(&self, option: &Choice) -> String {
        let kind = match option.kind {
            3 => "opt_string",
            4 => "opt_integer",
            5 => "opt_boolean",
            6 => "opt_user",
            7 => "opt_channel",
            8 => "opt_role",
            9 => "opt_mentionable",
            10 => "opt_number",
            11 => "opt_attachment",
            _ => "opt_default",
        };
        let need = if option.required {
            "required"
        } else {
            "optional"
        };
        format!("*({}, {})*", self.said(kind), self.said(need))
    }

    fn category_menu(&self, shown: Option<Category>) -> Component {
        let hint = match shown {
            Some(_) => "select_other_category_placeholder",
            None => "select_category_placeholder",
        };
        let choices = Category::ALL.map(|category| MenuChoice {
            label: self.label(category),
            value: format!("{CATEGORY}{}", category.key()),
            emoji: PartialEmoji::written("📁"),
            is_chosen: shown == Some(category),
            ..MenuChoice::default()
        });
        let asked = Asked::one(CATEGORY_MENU, self.said(hint));
        Component::menu(Menu::of_choices(asked, choices.into()))
    }

    fn command_menu(&self, commands: &[&Command], shown: Option<&Command>) -> Component {
        let hint = match shown {
            Some(_) => "select_other_command_placeholder",
            None => "select_command_placeholder",
        };
        let commands = commands.iter().take(MOST_CHOICES);
        let choices = commands.map(|command| MenuChoice {
            label: format!("/{}", command.name),
            value: format!("{COMMAND}{}", command.name),
            description: Some(shortened(&command.description, LONGEST_CHOICE)),
            is_chosen: shown.is_some_and(|shown| shown.name == command.name),
            ..MenuChoice::default()
        });
        let asked = Asked::one(COMMAND_MENU, self.said(hint));
        Component::menu(Menu::of_choices(asked, choices.collect()))
    }

    fn home_button(&self) -> Button {
        Button::new(Style::Primary, HOME, self.said("btn_home")).with_emoji("🏠")
    }

    fn search_button(&self) -> Button {
        Button::new(Style::Success, SEARCH, self.said("btn_search")).with_emoji("🔍")
    }

    fn label(&self, category: Category) -> String {
        self.said(&format!("category_{}", category.key()))
    }

    fn about(&self, category: Category) -> String {
        self.said(&format!("category_{}_desc", category.key()))
    }

    /// `lines` as far as they fit.
    fn joined(&self, lines: &[String], longest: usize) -> String {
        joined_within(lines, "\n", longest, |count| {
            let count = count.to_string();
            said_with(self.lang, "c6_info_and_more", &[("count", &count)])
        })
    }

    fn counted(&self, name: &str, count: usize) -> String {
        let count = count.to_string();
        said_with(self.lang, &format!("help_{name}"), &[("count", &count)])
    }

    fn said(&self, name: &str) -> String {
        said(self.lang, &format!("help_{name}"))
    }
}

fn container(color: u32, title: String, parts: Vec<Component>, footer: &str) -> Component {
    let mut shown = vec![Component::text(format!("### {title}"))];
    shown.extend(parts);
    shown.push(Component::separator(false));
    shown.push(Component::text(format!("-# {footer}")));
    Component::container(Some(color), shown)
}
