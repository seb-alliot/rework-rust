use runique::prelude::*;

model! {
    ClanMemberContribution,
    table: "clan_member_contributions",
    pk: id => Pk,
    {
        guild_id: text [required],
        clan_id: Pk [required],
        user_id: text [required],
        // Points accumulés dans ce clan pour cette saison
        xp: int [default: 0],
        // Numéro de la saison
        season: int [default: 1],
        created_at: timestamp_tz [auto_now],
        updated_at: timestamp_tz [auto_now_update],

        // Rang d'un participant = nombre de contributions du même clan ayant plus de
        // points. Sans cet index, la recherche publique lit la saison entière.
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        belongs_to: Clan via clan_id [cascade],
    },
    meta: {
        unique_together: [(guild_id, clan_id, user_id, season)],
        indexes: [(guild_id, clan_id, season, xp)],
    },
}
