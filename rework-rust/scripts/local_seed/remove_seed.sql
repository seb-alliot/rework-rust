-- =============================================================================
-- Retire de la base LOCALE `kotbo` tout ce que `seed.sql` a créé, et rien d'autre.
--
-- Une ligne du seed se reconnaît à sa clé primaire préfixée `seed-` (les lignes
-- réelles ont des identifiants cuid, sans tiret). Les enfants sont supprimés
-- avant leurs parents. SQL pur, une seule transaction, même garde-fou que seed.sql.
--
-- Attention : ce que tu aurais créé toi-même SOUS une ligne du seed (une réponse
-- à un formulaire du seed, une carte dans une liste du seed…) part avec elle,
-- par les suppressions en cascade de la base.
-- =============================================================================

BEGIN;

DO $guard$
DECLARE
    addr inet := inet_server_addr();
    guild_count bigint;
BEGIN
    IF current_database() <> 'kotbo' THEN
        RAISE EXCEPTION 'suppression du seed refusée : la base est « % », pas « kotbo »', current_database();
    END IF;
    IF addr IS NOT NULL
       AND NOT (addr <<= inet '127.0.0.0/8' OR addr = inet '::1' OR host(addr) = '::ffff:127.0.0.1') THEN
        RAISE EXCEPTION 'suppression du seed refusée : le serveur PostgreSQL (%) n''est pas en local', addr;
    END IF;
    SELECT count(*) INTO guild_count FROM guilds;
    IF guild_count > 10 THEN
        RAISE EXCEPTION 'suppression du seed refusée : % serveurs dans cette base, elle ne ressemble pas à une base d''essai', guild_count;
    END IF;
END
$guard$;

DELETE FROM aegis_detections WHERE id LIKE 'seed-%';
DELETE FROM member_invites WHERE id LIKE 'seed-%';
DELETE FROM guild_invites WHERE id LIKE 'seed-%';
DELETE FROM giveaways WHERE id LIKE 'seed-%';
DELETE FROM suggestions WHERE id LIKE 'seed-%';
DELETE FROM reputation_votes WHERE id LIKE 'seed-%';
DELETE FROM member_levels WHERE id LIKE 'seed-%';
DELETE FROM audit_events WHERE id LIKE 'seed-%';
DELETE FROM message_logs WHERE id LIKE 'seed-%';
DELETE FROM dashboard_audit_logs WHERE id LIKE 'seed-%';
DELETE FROM analytics_alert_events WHERE id LIKE 'seed-%';
DELETE FROM analytics_alert_rules WHERE id LIKE 'seed-%';
DELETE FROM analytics_saved_views WHERE id LIKE 'seed-%';
DELETE FROM rpg_quests WHERE id LIKE 'seed-%';
DELETE FROM guild_regulation_articles WHERE id LIKE 'seed-%';
DELETE FROM news_articles WHERE id LIKE 'seed-%';
DELETE FROM event_participants WHERE id LIKE 'seed-%';
DELETE FROM custom_event_registrations WHERE id LIKE 'seed-%';
DELETE FROM events WHERE id LIKE 'seed-%';
DELETE FROM doing_list_item_links WHERE id LIKE 'seed-%';
DELETE FROM doing_list_events WHERE id LIKE 'seed-%';
DELETE FROM doing_list_items WHERE id LIKE 'seed-%';
DELETE FROM doing_list_columns WHERE id LIKE 'seed-%';
DELETE FROM doing_lists WHERE id LIKE 'seed-%';
DELETE FROM ticket_blacklist WHERE id LIKE 'seed-%';
DELETE FROM ticket_macros WHERE id LIKE 'seed-%';
DELETE FROM ticket_satisfactions WHERE id LIKE 'seed-%';
DELETE FROM tickets WHERE id LIKE 'seed-%';
DELETE FROM transcripts WHERE id LIKE 'seed-%';
DELETE FROM workflow_execution_steps WHERE id LIKE 'seed-%';
DELETE FROM workflow_executions WHERE id LIKE 'seed-%';
DELETE FROM workflows WHERE id LIKE 'seed-%';
DELETE FROM banned_words WHERE id LIKE 'seed-%';
DELETE FROM linked_accounts WHERE id LIKE 'seed-%';
DELETE FROM ban_appeal_blacklist WHERE id LIKE 'seed-%';
DELETE FROM ban_appeal_sanctions WHERE id LIKE 'seed-%';
DELETE FROM ban_appeals WHERE id LIKE 'seed-%';
DELETE FROM ban_appeal_configs WHERE id LIKE 'seed-%';
DELETE FROM member_reports WHERE id LIKE 'seed-%';
DELETE FROM sanction_deletions WHERE id LIKE 'seed-%';
DELETE FROM sanction_evidence_files WHERE id LIKE 'seed-%';
DELETE FROM sanction_reports WHERE id LIKE 'seed-%';
DELETE FROM sanctions WHERE id LIKE 'seed-%';
DELETE FROM recruitment_panels WHERE id LIKE 'seed-%';
DELETE FROM recruitment_candidatures WHERE id LIKE 'seed-%';
DELETE FROM recruitment_forms WHERE id LIKE 'seed-%';
DELETE FROM custom_form_submissions WHERE id LIKE 'seed-%';
DELETE FROM custom_forms WHERE id LIKE 'seed-%';
DELETE FROM mentor_reports WHERE id LIKE 'seed-%';
DELETE FROM tutoring_logs WHERE id LIKE 'seed-%';
DELETE FROM tutoring_checklist_progress WHERE id LIKE 'seed-%';
DELETE FROM tutoring_items WHERE id LIKE 'seed-%';
DELETE FROM testing_periods WHERE id LIKE 'seed-%';
DELETE FROM staff_resignations WHERE id LIKE 'seed-%';
DELETE FROM staff_poll_votes WHERE id LIKE 'seed-%';
DELETE FROM staff_poll_options WHERE id LIKE 'seed-%';
DELETE FROM staff_polls WHERE id LIKE 'seed-%';
DELETE FROM staff_tasks WHERE id LIKE 'seed-%';
DELETE FROM staff_meeting_presences WHERE id LIKE 'seed-%';
DELETE FROM staff_meetings WHERE id LIKE 'seed-%';
DELETE FROM staff_absences WHERE id LIKE 'seed-%';
DELETE FROM staff_member_hierarchy_grades WHERE id LIKE 'seed-%';
DELETE FROM staff_members WHERE id LIKE 'seed-%';
DELETE FROM staff_roles WHERE id LIKE 'seed-%';
DELETE FROM staff_hierarchies WHERE id LIKE 'seed-%';
DELETE FROM staff_clearance_levels WHERE id LIKE 'seed-%';
DELETE FROM member_profiles WHERE id LIKE 'seed-%';

COMMIT;
