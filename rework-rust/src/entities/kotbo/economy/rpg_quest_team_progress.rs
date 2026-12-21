use runique::prelude::*;

// Avancement collectif d'une équipe sur une quête de portée TEAM.
model! {
    RpgQuestTeamProgress,
    table: "rpg_quest_team_progress",
    columns: camelCase,
    pk: id => Pk,
    {
        guild_id: text [required],
        quest_id: Pk [required],

        team_key: text [required],
        team_name: text [required],

        window_key: text [required],

        current: int [default: 0],
        target: int [required],

        completed_at: timestamp [nullable],
        // Posé avant le versement : une équipe n'est jamais payée deux fois.
        rewarded_at: timestamp [nullable],

        updated_at: timestamp [auto_now_update],
    },
    relations: {
        belongs_to: Guild via guild_id [cascade, cascade] as "rpg_quest_team_progress_guildId_fkey",
        belongs_to: RpgQuest via quest_id [cascade, cascade] as "rpg_quest_team_progress_questId_fkey",
    },
    meta: {
        unique_together: [
            (quest_id, team_key, window_key) as "rpg_quest_team_progress_questId_teamKey_windowKey_key",
        ],
        indexes: [
            (guild_id, window_key) as "rpg_quest_team_progress_guildId_windowKey_idx",
        ],
    },
}
