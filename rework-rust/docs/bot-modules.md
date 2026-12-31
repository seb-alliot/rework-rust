# Ajouter un module au bot Rust

Un module du bot est une crate de `src/discord/<module>`. Elle déclare à un seul endroit ses
commandes, ses boutons, ses formulaires, ce qu'elle écoute et ses tâches. `discord_bot` lit
cette déclaration et s'occupe du reste : refus, module éteint, journal, statistiques, erreurs,
partage avec le bot TypeScript.

## Les étapes

1. Créer `src/discord/community/suggestions/` avec un `Cargo.toml` copié de `general_commands`. Un module
   qui écoute des événements ajoute `twilight-model.workspace = true`.
2. Dans le `Cargo.toml` de `rework-rust`, ajouter la ligne à côté des autres crates `discord_` :
   `discord_suggestions = { path = "src/discord/community/suggestions" }`.
3. Ajouter la dépendance dans `src/discord/core/bot/Cargo.toml`, puis le module dans `MODULES`
   (`src/discord/core/bot/modules.rs`).
4. Dans `apps/bot/src/services/core/rustOwnership.ts`, ajouter la clé à `RUST_MODULES`, et retirer du
   bot TypeScript le code du module. Il n'y garde que la déclaration de ses commandes.
5. Déployer les deux bots ensemble : chaque module n'a qu'un propriétaire, fixé dans le code.

## La déclaration

Exemple inventé, avec un peu de tout :

```rust
pub static MODULE: Module = Module {
    commands: &[
        Command::typed("suggest", |call| Box::pin(create::from_command(call)))
            .completed_by(|call| Box::pin(create::complete(call))),
        Command::on_message("Suggérer", |call| Box::pin(create::from_message(call))),
    ],
    registered_prefixes: &["suggest_vote:"],
    components: &[
        Component::button(CustomId::StartsWith("suggest_vote:"), |call| Box::pin(vote::vote(call))),
        Component::button(CustomId::Is("suggest_form_open"), |call| Box::pin(form::open(call))),
    ],
    forms: &[SentForm::new(CustomId::Is("suggest_form_modal"), |call| Box::pin(form::sent(call)))],
    listeners: &[Listener::to(
        &[EventType::MemberRemove],
        Intents::GUILD_MEMBERS,
        |heard| Box::pin(leaving::forget(heard)),
    )
    .even_when_off()],
    tasks: &[Task {
        name: "suggestions-reminder",
        times: "*/5 * * * *",
        run: |engine| Box::pin(reminders::send(engine)),
    }],
    ..Module::of(Some("suggestions"))
};
```

Chaque traitement est une fonction ordinaire :

```rust
pub async fn vote(call: &ComponentCall) -> Result<(), Failed> { … }
```

La clé (`suggestions`) est celle du registre des modules. Ce qui n'y figure pas (`/ping`,
`/reminder`) se déclare avec `..Module::of(None)`, et ne peut pas écouter d'événements. Côté
TypeScript, ses commandes vont dans `RUST_COMMANDS`, et `isLeftToRust` nomme ses boutons.

## Les noms des boutons et des formulaires

- `registered_prefixes` recopie `interactionPrefixes` du registre
  (`packages/contracts/src/types/modules.ts`), sans rien ajouter. Eux seuls sont refusés quand le
  module est éteint, et comptés dans ses statistiques.
  Seule exception : `wpage_select`, oublié par le registre, donnait des rôles module éteint.
- `prefixes_of_others` nomme les boutons du module que le registre donne à un autre (`vcaptcha:`, à
  `security_verification`) : ils s'éteignent et se comptent avec cet autre module, mais sont au bot
  Rust avec celui qui les déclare. Côté TypeScript, ils figurent dans `MISPLACED_PREFIXES`
  (`apps/bot/src/services/core/rustOwnership.ts`).
- Un bouton absent de cette liste (`suggest_form_open`, `bday:`) appartient quand même au module.
  Il doit alors figurer dans `UNDECLARED_PREFIXES`
  (`apps/bot/src/services/core/rustOwnership.ts`), sinon le bot TypeScript ne sait pas qu'il doit
  se taire.
- Le premier qui correspond répond, dans l'ordre de la déclaration : le nom le plus précis d'abord.

## Répondre

| Besoin | Fonction de `call` |
| --- | --- |
| Répondre à tous, ou au membre seul | `answer`, `answer_privately` |
| Faire patienter, puis répondre | `answer_later` ou `answer_later_privately`, puis `edit_answer` |
| Changer le message du bouton | `update`, ou `update_later` puis `update` |
| Ouvrir un formulaire | `open_form(&Form::new(…).with("Titre", TextField::line("title")))` |
| Compléter une option | `suggest(&[Suggestion { … }])` |

Discord attend la première réponse trois secondes. Un second `answer` envoie un message de plus.
Une erreur se remonte avec `?` : le membre est prévenu et l'erreur est notée.

## Lire ce qui est demandé

- Commande : `path()` pour la sous-commande, puis `text`, `integer`, `boolean`, `member`,
  `channel`, `role` avec le nom de l'option ; `typed()` pour l'option en cours de saisie ;
  `target_member()` et `target_message()` pour un menu contextuel.
- Bouton ou menu : `custom_id`, `values`, `resolved`, `message`.
- Formulaire : `text`, `chosen`, `is_checked`.
- Partout : `engine`, `user`, `guild_id`, `settings`, `lang`, `channel_ids`, `role_ids`.

## Écouter Discord

- Chaque écouteur donne les intents dont ses événements ont besoin. Ils sont demandés à la
  connexion : en ajouter un demande un redémarrage.
- `GUILD_MEMBERS`, `GUILD_PRESENCES` et `MESSAGE_CONTENT` sont privilégiés : s'ils ne sont pas
  autorisés sur le portail des développeurs, Discord refuse la connexion entière.
- L'écouteur n'est appelé que si le module est allumé sur le serveur, et si le
  serveur n'est pas servi par une autre instance. `even_when_off()` lève la condition « allumé ».
- Les événements sont traités en même temps, donc sans ordre garanti. `in_channel_order()` fait
  attendre à chaque message que le module en ait fini avec le précédent du même salon : pour ce qui
  dépend du message d'avant, comme un comptage.
- 32 traitements à la fois par connexion. Au-delà de 2 000 en attente, les suivants sont perdus et
  le journal le dit.

## Les tâches

- `name` fixe la seconde du départ, `times` prend cinq champs cron. L'heure est celle de la machine ;
  un fuseau imposé (`Europe/Paris`) n'est pas géré.
- Une tâche portée est retirée de `apps/bot/src/events/crons.ts`, sinon les deux bots la lancent.
- Elle tourne une fois pour tous les serveurs : à elle de passer ceux où
  `servers::is_served_here` ou `servers::runs` répond non.

## Répondre au dashboard

Le dashboard est un autre processus. Il écrit lui-même en base et sur Discord ; il ne demande au
bot que ce qui touche à sa mémoire (les vocaux temporaires, par exemple).

- Côté page : `base_redis::asked_of_bot::ask(engine, module, nom, guild_id, corps, attente)`.
  `NoBot` veut dire que le bot Rust ne tourne pas, ou que Redis n'est pas réglé.
- Côté module : une ligne `Requested { name, run }` dans `requests`. `run` rend le JSON de la
  réponse, refus compris ; un `Failed` est noté au journal.
- Passé l'attente, une demande non prise est retirée de la liste et n'est jamais faite.
- Exemple : `src/discord/channels/temp_voice/from_dashboard/`. La réponse y porte `status` et `message`, plus
  `code` pour un refus.
- Côté TypeScript : `services/core/askRustBot.ts` dépose dans la même liste. `askRustBot` attend la
  réponse, `tellRustBot` non.

## Écrire avant l'arrêt

Un module qui garde des compteurs en mémoire les écrit dans `before_stop`. Le bot l'appelle à
l'arrêt, une fois les événements, les réponses, les tâches et les demandes finis. Exemple :
`src/discord/analytics/waiting/`.

## Prévenir le reste de Kotbo

Les quêtes, les automatisations et les webhooks écoutent encore dans le bot TypeScript. Une fois
l'écriture enregistrée, `base_bot::told::business_events::announce` leur annonce l'événement. Il
n'y a pas d'autre canal ; un événement absent de `BusinessEvent` s'y ajoute.
