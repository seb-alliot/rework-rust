use runique::prelude::*;

model! {
    RpgAdventureEvent,
    table: "rpg_adventure_events",
    columns: camelCase,
    pk: id => Pk,
    {
        // null = global (évènements fournis de base)
        guild_id: text [nullable],
        title: text [required],
        // Le texte de l'événement (ex: "Vous croisez un marchand suspect...")
        description: text [required],
        emoji: text [default: "🌲"],

        // Choix possibles sous forme de JSON pour flexibilité (options, requis, effets)
        // Format : Array<{ text: string, hpEffect: number, coinEffect: number, xpEffect: number, minLevel: number }>
        choices: json_binary [required],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_adventure_events_guildId_fkey",
    },
}
