use runique::prelude::*;

// A sea explored by the whole guild. The map is computed from `seed` and
// `size`; only the exploration is stored. Every action locks this row.
model! {
    ArchipelagoSea,
    table: "archipelago_seas",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        // Rank of the sea in the guild, from 1
        number: int [required],
        seed: int [required],
        size: text [required],
        // SUNNY | ICE | MIST | CORAL | FIRE
        theme: text [default: "SUNNY"],

        // Discovered cells, "q,r"
        discovered: array(text) [nullable, default: []],
        // Islands whose lighthouse is lit
        lit: array(i32) [nullable, default: []],
        // Cells of the wrecks already searched
        looted: array(text) [nullable, default: []],
        // Goods given to the town near the start
        town_gifts: int [default: 0],
        // Last day the white whale was photographed, "2026-12-22"
        whale_photo_day: text [nullable],
        // Last exploration milestone reached: 0, 50 or 100
        milestone: int [default: 0],
        // Last day the siege and the pillage were announced
        raid_notice: text [nullable],
        // Day the town, pillaged the day before, pays no bonus
        pillaged_on: text [nullable],

        started_at: timestamp [auto_now],
        // Fully explored: the next sea is open
        completed_at: timestamp [nullable],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "archipelago_seas_guildId_fkey",
        has_many: ArchipelagoSailor via sea_id as sailors,
        has_many: ArchipelagoDiscovery via sea_id as discoveries,
        has_many: ArchipelagoKrakenHit via sea_id as kraken_hits,
        has_many: ArchipelagoRaidHit via sea_id as raid_hits,
    },
    meta: {
        unique_together: [
            (guild_id, number) as "archipelago_seas_guildId_number_key",
        ],
    },
}
