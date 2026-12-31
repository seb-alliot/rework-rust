//! The commands of the economy: the purses, the games of chance, the shop of the server
//! and the quests.
pub mod gambling;
pub mod purses;
pub mod quests;
pub mod renewals;
pub mod shop;

use twilight_model::gateway::{Intents, event::EventType};

use discord_shared::module::{Command, Component, CustomId, Listener, Module, SentForm, Task};
use gambling::{dice::Dice, guess::Guess, roulette::Roulette, rps::Rps};
use purses::{
    answers::Answered,
    choices::{Source, complete},
    earnings::{Daily, Work},
    gifts::{GiveCoins, GiveItem},
    items::Items,
    staff::{RemoveCoins, RemoveItem, SpawnItem},
    wealth::{Coins, Richest},
};

/// As in the registry of the modules, which `/rpg` and the Tower are in too.
const ECONOMY: &str = "economy";

const MESSAGES: Intents = Intents::GUILD_MESSAGES.union(Intents::MESSAGE_CONTENT);

/// `shop:` isn't among the prefixes the registry gives the module:
/// `UNDECLARED_PREFIXES` of the TypeScript bot names it.
pub static MODULE: Module = Module {
    commands: &[
        Command::typed("coins", |call| Box::pin(Coins::run(call))),
        Command::typed("richest", |call| Box::pin(Richest::run(call))),
        Command::typed("daily", |call| Box::pin(Daily::run(call))),
        Command::typed("work", |call| Box::pin(Work::run(call))),
        Command::typed("economy-info", |call| Box::pin(purses::guide::show(call))),
        Command::typed("items", |call| Box::pin(Items::run(call))),
        Command::typed("give-coins", |call| Box::pin(GiveCoins::run(call))),
        Command::typed("give-item", |call| Box::pin(GiveItem::run(call)))
            .completed_by(|call| Box::pin(complete(call, Source::OwnBag))),
        Command::typed("remove-coins", |call| Box::pin(RemoveCoins::run(call))),
        Command::typed("remove-item", |call| Box::pin(RemoveItem::run(call)))
            .completed_by(|call| Box::pin(complete(call, Source::MemberBag))),
        Command::typed("spawn-item", |call| Box::pin(SpawnItem::run(call)))
            .completed_by(|call| Box::pin(complete(call, Source::Server))),
        Command::typed("games", |call| Box::pin(gambling::games::show(call))),
        Command::typed("dice", |call| Box::pin(Dice::run(call))),
        Command::typed("rps", |call| Box::pin(Rps::run(call))),
        Command::typed("roulette", |call| Box::pin(Roulette::run(call))),
        Command::typed("guess", |call| Box::pin(Guess::run(call))),
        Command::typed("shop", |call| Box::pin(shop::open(call))),
    ],
    components: &[
        Component::button(CustomId::StartsWith("shop:"), |call| {
            Box::pin(shop::pressed(call))
        }),
        Component::menu(CustomId::StartsWith("shop:"), |call| {
            Box::pin(shop::chosen(call))
        }),
    ],
    forms: &[SentForm::new(CustomId::StartsWith("shop:order:"), |call| {
        Box::pin(shop::sent(call))
    })],
    listeners: &[
        Listener::to(&[EventType::MessageCreate], MESSAGES, |heard| {
            Box::pin(gambling::proposals::heard(heard))
        }),
        Listener::to(&[EventType::MessageCreate], MESSAGES, |heard| {
            Box::pin(quests::on_message(heard))
        }),
        Listener::to(
            &[EventType::ReactionAdd],
            Intents::GUILD_MESSAGE_REACTIONS,
            |heard| Box::pin(quests::on_reaction(heard)),
        ),
        Listener::to(&[EventType::ThreadCreate], Intents::GUILDS, |heard| {
            Box::pin(quests::on_thread(heard))
        }),
        Listener::to(
            &[EventType::VoiceStateUpdate],
            Intents::GUILDS.union(Intents::GUILD_VOICE_STATES),
            |heard| Box::pin(quests::on_voice(heard)),
        ),
    ],
    tasks: &[Task {
        name: "shop-renewals",
        times: "7-59/15 * * * *",
        run: |engine| Box::pin(renewals::run(engine)),
    }],
    requests: &[quests::relayed::EVENT],
    ..Module::of(Some(ECONOMY))
};
