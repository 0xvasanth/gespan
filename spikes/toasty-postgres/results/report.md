# Kinds on Postgres

| Kind | Tables | DDL statements | Applied | Constraints | Constraints that ran |
| --- | --- | --- | --- | --- | --- |
| gespan | 44 | 1 | 1 | 88 | 7 |
| settings | 1 | 1 | 1 | 0 | 0 |
| counters | 1 | 1 | 1 | 0 | 0 |
| browser | 4 | 1 | 1 | 1 | 1 |
| graph | 5 | 1 | 1 | 23 | 6 |

## Failures

- gespan constraint `CREATE TRIGGER IF NOT EXISTS session_reminders_due_insert BEFORE INSERT ON session_reminde`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS session_reminders_due_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS workspace_snapshot_one_insert BEFORE INSERT ON workspace_snap`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS workspace_snapshot_one_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS session_reminders_session_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS session_reminders_session_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS pilot_transcripts_session_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS pilot_turns_transcript_insert BEFORE INSERT ON pilot_turns`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS pilot_blocks_transcript_insert BEFORE INSERT ON pilot_blocks`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS sessions_delete_cascade AFTER DELETE ON sessions`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS pilot_transcripts_delete_cascade`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_columns_board_id_fk_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_columns_board_id_fk_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_cards_board_id_fk_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_cards_board_id_fk_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_cards_column_id_fk_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_cards_column_id_fk_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_activity_board_id_fk_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_activity_board_id_fk_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_activity_card_id_fk_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_activity_card_id_fk_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_card_meta_card_id_fk_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_card_meta_card_id_fk_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_labels_board_id_fk_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_labels_board_id_fk_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_card_labels_card_id_fk_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_card_labels_card_id_fk_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_card_labels_label_id_fk_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_card_labels_label_id_fk_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_subtasks_card_id_fk_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_subtasks_card_id_fk_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_comments_card_id_fk_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_comments_card_id_fk_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_card_projects_card_id_fk_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_card_projects_card_id_fk_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_card_relations_card_id_fk_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_card_relations_card_id_fk_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_card_relations_related_card_id_fk_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_card_relations_related_card_id_fk_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_fields_board_id_fk_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_fields_board_id_fk_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_card_field_values_card_id_fk_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_card_field_values_card_id_fk_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_card_field_values_field_id_fk_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_card_field_values_field_id_fk_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_card_links_card_id_fk_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_card_links_card_id_fk_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_settings_board_id_fk_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_settings_board_id_fk_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_views_board_id_fk_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_views_board_id_fk_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS boards_cascade AFTER DELETE ON boards`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_cards_cascade AFTER DELETE ON board_cards`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_labels_cascade AFTER DELETE ON board_labels`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_fields_cascade AFTER DELETE ON board_fields`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_columns_in_use BEFORE DELETE ON board_columns`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_card_relations_kind_insert`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS board_card_relations_kind_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS automation_runs_need_their_automation`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS automation_event_claims_need_their_automation`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS automations_delete_their_runs_and_claims`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS review_drafts_need_their_automation`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS automations_delete_their_review_drafts`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS flow_runs_need_their_flow`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS flow_visits_need_their_run`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS flows_delete_their_runs`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS flow_runs_delete_their_visits`: syntax error at or near "NOT"
- gespan constraint `CREATE VIRTUAL TABLE IF NOT EXISTS task_decisions_fts USING fts5(`: syntax error at or near "VIRTUAL"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS task_decisions_fts_ai AFTER INSERT ON task_decisions BEGIN`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS task_decisions_fts_ad AFTER DELETE ON task_decisions BEGIN`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS task_decisions_fts_au`: syntax error at or near "NOT"
- gespan constraint `INSERT INTO task_decisions_fts(task_decisions_fts) SELECT 'rebuild'`: relation "task_decisions_fts" does not exist
- gespan constraint `CREATE VIRTUAL TABLE IF NOT EXISTS task_decisions_vec USING vec0(`: syntax error at or near "VIRTUAL"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS session_links_sessions_insert BEFORE INSERT ON session_links`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS session_links_sessions_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS session_links_depth_insert BEFORE INSERT ON session_links`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS session_links_depth_update`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS orch_effects_session_insert BEFORE INSERT ON orch_effects`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS mailbox_messages_to_insert BEFORE INSERT ON mailbox_messages`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS mailbox_sessions_delete AFTER DELETE ON sessions`: syntax error at or near "NOT"
- gespan constraint `CREATE TRIGGER IF NOT EXISTS orchestrator_sessions_delete_cascade AFTER DELETE ON sessions`: syntax error at or near "NOT"
- graph constraint `CREATE TRIGGER IF NOT EXISTS graph_nodes_kind_insert BEFORE INSERT ON graph_nodes`: syntax error at or near "NOT"
- graph constraint `CREATE TRIGGER IF NOT EXISTS graph_nodes_kind_update BEFORE UPDATE ON graph_nodes`: syntax error at or near "NOT"
- graph constraint `CREATE TRIGGER IF NOT EXISTS graph_edges_kind_insert BEFORE INSERT ON graph_edges`: syntax error at or near "NOT"
- graph constraint `CREATE TRIGGER IF NOT EXISTS graph_edges_kind_update BEFORE UPDATE ON graph_edges`: syntax error at or near "NOT"
- graph constraint `CREATE TRIGGER IF NOT EXISTS graph_edges_basis_insert BEFORE INSERT ON graph_edges`: syntax error at or near "NOT"
- graph constraint `CREATE TRIGGER IF NOT EXISTS graph_edges_basis_update BEFORE UPDATE ON graph_edges`: syntax error at or near "NOT"
- graph constraint `CREATE TRIGGER IF NOT EXISTS graph_edges_valid_insert BEFORE INSERT ON graph_edges`: syntax error at or near "NOT"
- graph constraint `CREATE TRIGGER IF NOT EXISTS graph_edges_valid_update BEFORE UPDATE ON graph_edges`: syntax error at or near "NOT"
- graph constraint `CREATE TRIGGER IF NOT EXISTS graph_edges_no_loop_insert BEFORE INSERT ON graph_edges`: syntax error at or near "NOT"
- graph constraint `CREATE TRIGGER IF NOT EXISTS graph_edges_no_loop_update BEFORE UPDATE ON graph_edges`: syntax error at or near "NOT"
- graph constraint `CREATE TRIGGER IF NOT EXISTS graph_runs_status_insert BEFORE INSERT ON graph_runs`: syntax error at or near "NOT"
- graph constraint `CREATE TRIGGER IF NOT EXISTS graph_runs_status_update BEFORE UPDATE ON graph_runs`: syntax error at or near "NOT"
- graph constraint `CREATE TRIGGER IF NOT EXISTS graph_edges_src_fk_insert BEFORE INSERT ON graph_edges`: syntax error at or near "NOT"
- graph constraint `CREATE TRIGGER IF NOT EXISTS graph_edges_src_fk_update BEFORE UPDATE ON graph_edges`: syntax error at or near "NOT"
- graph constraint `CREATE TRIGGER IF NOT EXISTS graph_edges_dst_fk_insert BEFORE INSERT ON graph_edges`: syntax error at or near "NOT"
- graph constraint `CREATE TRIGGER IF NOT EXISTS graph_edges_dst_fk_update BEFORE UPDATE ON graph_edges`: syntax error at or near "NOT"
- graph constraint `CREATE TRIGGER IF NOT EXISTS graph_nodes_cascade AFTER DELETE ON graph_nodes`: syntax error at or near "NOT"

## Typed round trip

- push_schema created 3 tables
- create with an auto id gave id 1
- update + filter on an optional indexed column: 1 row
- unique field refuses a duplicate: true
- indexed filter read back 1 flag
- composite index filter: 1 decision
- a rolled-back transaction left no row: true
- raw toasty::sql with $1 placeholders: ran
- raw toasty::sql with ?1 placeholders (core's style): failed (db error: ERROR: operator does not exist: ? integer
HINT: No operator matches the given name and argument type. You might need to add an explicit type cast.)

All steps passed.
