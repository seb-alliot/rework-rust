use runique::prelude::*;

model! {
    Giveaway,
    table: "giveaways",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        channel_id: text [required],
        message_id: text [nullable],
        prize: text [required],
        description: text [nullable],
        winner_count: int [default: 1],
        ends_at: timestamp [required],
        ended: bool [default: false],
        // Auteur du giveaway, affiché sur la page publique. `null` pour les
        // giveaways créés avant l'ajout de la colonne.
        created_by_id: text [nullable],

        // Array of User IDs
        participants: array(text) [nullable, default: []],
        // Array of User IDs
        winners: array(text) [nullable, default: []],

        // RPG / Économie additionnels
        rpg_xp: int [default: 0],
        rpg_coins: int [default: 0],
        rpg_item_id: text [nullable],
        need_validation: bool [default: false],
        // PENDING, APPROVED, REJECTED
        validation_status: text [default: "APPROVED"],
        // Gagnants potentiels en attente de validation
        pending_winners: array(text) [nullable, default: []],

        // Surcharges d'apparence propres à ce concours, mêmes clefs que les réglages
        // du serveur dans `GiveawayConfig`. Permet un concours d'Halloween aux
        // couleurs différentes sans toucher au réglage de tout le serveur.
        style_overrides: json_binary [nullable],

        // Tirage strictement égalitaire : ni chances de rôle, ni bonus de clan, même
        // si le serveur en a configuré. Un concours ouvert à tous sans avantage reste
        // possible sans devoir désactiver les réglages du serveur.
        ignore_bonuses: bool [default: false],

        // Conditions de participation propres au concours (`GiveawayCondition[]`,
        // voir giveawayConditions.ts). `null` = concours antérieur : il garde le
        // filtre du serveur (`GiveawayConfig`). Une liste, même vide, est explicite
        // et ignore ce filtre.
        conditions: json_binary [nullable],

        // Événement planifié Discord miroir du concours, supprimé à la clôture.
        discord_event_id: text [nullable],

        created_at: timestamp [auto_now],
        updated_at: timestamp [auto_now_update],

        // La page publique liste les giveaways d'un serveur en séparant ceux en
        // cours de ceux terminés, triés par date de fin.
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "giveaways_guildId_fkey",
    },
    meta: {
        indexes: [
            (guild_id, ended, ends_at) as "giveaways_guildId_ended_endsAt_idx",
        ],
    },
}
