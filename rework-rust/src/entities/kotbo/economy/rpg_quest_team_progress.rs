use runique::prelude::*;

// Avancement collectif d'une équipe sur une quête de portée TEAM.
model! {
    RpgQuestTeamProgress,
    table: "rpg_quest_team_progress",
    pk: id => Pk,
    {
        guild_id: text [required],
        quest_id: Pk [required],

        team_key: text [required],
        team_name: text [required],

        window_key: text [required],

        current: int [default: 0],
        target: int [required],

        completed_at: timestamp_tz [nullable],
        // Posé avant le versement : une équipe n'est jamais payée deux fois.
        rewarded_at: timestamp_tz [nullable],

        updated_at: timestamp_tz [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade],
        belongs_to: RpgQuest via quest_id [cascade],
    },
    meta: {
        unique_together: [(quest_id, team_key, window_key)],
        indexes: [(guild_id, window_key)],
    },
}
