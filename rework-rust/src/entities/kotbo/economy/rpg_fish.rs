use runique::prelude::*;

// Espèce de poisson propre à un serveur.
//
// Les espèces livrées de base vivent dans le code (`rpgFishCatalog.ts`), pas en base : une
// ligne du serveur portant le même nom les remplace, et `enabled = false` les retire. Le
// nom est aussi la clé des prises (`RpgFishCatch.fishName`) : c'est lui qui conserve la
// progression du carnet quand une espèce est personnalisée.
model! {
    RpgFish,
    table: "rpg_fish",
    pk: id => Pk,
    {
        guild_id: text [required],
        name: text [required],
        emoji: text [default: "🐟"],
        // COMMON | UNCOMMON | RARE | EPIC | LEGENDARY
        rarity: text [default: "COMMON"],
        value: int [default: 5],
        xp: int [default: 5],
        enabled: bool [default: true],

        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, name)],
    },
}
