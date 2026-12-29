use runique::prelude::*;

// A member in a sea.
model! {
    ArchipelagoSailor,
    table: "archipelago_sailors",
    columns: camelCase,
    pk: id => Pk,
    {
        sea_id: Pk [required],
        guild_id: text [required],
        user_id: text [required],

        position: text [required],
        supplies: int [required],
        // When the next supply starts to refill
        supplies_at: timestamp [required],
        cargo: array(text) [nullable, default: []],
        fragments: int [default: 0],
        renown: int [default: 0],
        // Day of the last action on each island: { "12": "2026-12-22" }
        visits: json_binary [default: "{}"],
        // Boat levels, sails, companion and decorations
        ship: json_binary [default: "{}"],
        // Encounter awaiting an answer: BOTTLE | MERCHANT | CASTAWAY | WHALE | PIRATES
        encounter: text [nullable],
        // Last call for help (one a day), and whether it still awaits an answer
        sos_at: timestamp [nullable],
        sos_open: bool [default: false],
        // Day of their last photo of the white whale
        photo_day: text [nullable],
        // Day of their last victory over each prowler: { "CORSAIR:0": "2026-12-22" }
        hunts: json_binary [default: "{}"],
        // Bounties of the day: { "day": "2026-12-22", "counts": { "KRAKEN": 2 }, "paid": ["CORSAIR"] }
        contracts: json_binary [default: "{}"],
        // Found the sunken treasure of this sea: one sailor per sea
        riddle_found: bool [default: false],
        // Last milestone of the sea whose shared bonus was paid
        bonus_paid: int [default: 0],
        // Raised by each action, so that an old button replays nothing
        version: int [default: 0],

        created_at: timestamp [auto_now],
        last_action_at: timestamp [auto_now],
    },
    relations: {
        belongs_to: ArchipelagoSea via sea_id [cascade, cascade] as "archipelago_sailors_seaId_fkey",
    },
    meta: {
        unique_together: [
            (sea_id, user_id) as "archipelago_sailors_seaId_userId_key",
        ],
        indexes: [
            (sea_id, renown) as "archipelago_sailors_seaId_renown_idx",
            (guild_id, user_id) as "archipelago_sailors_guildId_userId_idx",
        ],
    },
}
