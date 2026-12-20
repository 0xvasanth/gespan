CREATE TABLE "board_settings" (
    "board_id" TEXT NOT NULL,
    "run_with" BOOLEAN NOT NULL,
    "write_back" BOOLEAN NOT NULL,
    "ticket_status_changes" BOOLEAN NOT NULL,
    "auto_move_json" TEXT,
    "icon" TEXT,
    "color" TEXT,
    "default_view_id" TEXT,
    "display_json" TEXT,
    "priority_json" TEXT,
    "run_in_worktree" BOOLEAN,
    "run_worktree_choice" BOOLEAN,
    PRIMARY KEY ("board_id")
);
CREATE TABLE "flow_versions" (
    "id" TEXT NOT NULL,
    "flow_id" TEXT NOT NULL,
    "version" BIGINT NOT NULL,
    "status" TEXT NOT NULL,
    "definition_json" TEXT NOT NULL,
    "created_at" BIGINT NOT NULL,
    PRIMARY KEY ("id")
);
CREATE UNIQUE INDEX "flow_versions_number_idx" ON "flow_versions" ("flow_id", "version");
CREATE TABLE "session_links" (
    "child_session_id" TEXT NOT NULL,
    "parent_session_id" TEXT NOT NULL,
    "root_session_id" TEXT NOT NULL,
    "depth" BIGINT NOT NULL,
    "origin" TEXT NOT NULL,
    "wake" TEXT NOT NULL,
    "created_at" BIGINT NOT NULL,
    PRIMARY KEY ("child_session_id")
);
CREATE INDEX "session_links_parent_idx" ON "session_links" ("parent_session_id");
CREATE TABLE "automation_runs" (
    "id" TEXT NOT NULL,
    "automation_id" TEXT NOT NULL,
    "created_at" BIGINT NOT NULL,
    "run_json" TEXT NOT NULL,
    PRIMARY KEY ("id")
);
CREATE INDEX "automation_runs_history_idx" ON "automation_runs" ("automation_id", "created_at");
CREATE TABLE "board_columns" (
    "id" TEXT NOT NULL,
    "board_id" TEXT NOT NULL,
    "name" TEXT NOT NULL,
    "position" BIGINT NOT NULL,
    "role" TEXT,
    "color" TEXT,
    "wip_limit" BIGINT,
    "collapsed" BOOLEAN NOT NULL,
    PRIMARY KEY ("id")
);
CREATE INDEX "board_columns_board_idx" ON "board_columns" ("board_id", "position");
CREATE TABLE "board_card_field_values" (
    "card_id" TEXT NOT NULL,
    "field_id" TEXT NOT NULL,
    "value_json" TEXT NOT NULL,
    PRIMARY KEY ("card_id", "field_id")
);
CREATE INDEX "board_card_field_values_field_idx" ON "board_card_field_values" ("field_id");
CREATE TABLE "board_session_settings" (
    "session_key" TEXT NOT NULL,
    "may_change_status" BOOLEAN,
    PRIMARY KEY ("session_key")
);
CREATE TABLE "board_cards" (
    "id" TEXT NOT NULL,
    "board_id" TEXT NOT NULL,
    "column_id" TEXT NOT NULL,
    "number" BIGINT NOT NULL,
    "title" TEXT NOT NULL,
    "body" TEXT NOT NULL,
    "position" BIGINT NOT NULL,
    "link_kind" TEXT,
    "link_id" TEXT,
    "created_at" BIGINT NOT NULL,
    "updated_at" BIGINT NOT NULL,
    "title_from_ticket" BOOLEAN NOT NULL,
    "body_from_ticket" BOOLEAN NOT NULL,
    PRIMARY KEY ("id")
);
CREATE INDEX "board_cards_column_idx" ON "board_cards" ("column_id", "position");
CREATE INDEX "board_cards_link_idx" ON "board_cards" ("link_kind", "link_id");
CREATE TABLE "automations" (
    "id" TEXT NOT NULL,
    "definition_json" TEXT NOT NULL,
    "enabled" BOOLEAN NOT NULL,
    "next_run_at" BIGINT NOT NULL,
    "updated_at" BIGINT NOT NULL,
    PRIMARY KEY ("id")
);
CREATE INDEX "automations_due_idx" ON "automations" ("enabled", "next_run_at");
CREATE TABLE "pilot_blocks" (
    "session_id" TEXT NOT NULL,
    "seq" BIGINT NOT NULL,
    "block_id" TEXT NOT NULL,
    "block_json" TEXT NOT NULL,
    "search_text" TEXT NOT NULL,
    "is_user" BOOLEAN NOT NULL,
    "is_draft" BOOLEAN NOT NULL,
    PRIMARY KEY ("session_id", "seq")
);
CREATE UNIQUE INDEX "index_pilot_blocks_by_session_id_and_block_id" ON "pilot_blocks" ("session_id", "block_id");
CREATE INDEX "pilot_blocks_user" ON "pilot_blocks" ("session_id", "is_user", "is_draft");
CREATE TABLE "flow_runs" (
    "id" TEXT NOT NULL,
    "flow_id" TEXT NOT NULL,
    "status" TEXT NOT NULL,
    "created_at" BIGINT NOT NULL,
    "run_json" TEXT NOT NULL,
    PRIMARY KEY ("id")
);
CREATE INDEX "flow_runs_history_idx" ON "flow_runs" ("flow_id", "created_at");
CREATE INDEX "flow_runs_status_idx" ON "flow_runs" ("status");
CREATE TABLE "orch_effects" (
    "effect_id" TEXT NOT NULL,
    "kind" TEXT NOT NULL,
    "session_id" TEXT NOT NULL,
    "payload_json" TEXT NOT NULL,
    "state" TEXT NOT NULL,
    "attempts" BIGINT NOT NULL,
    "last_error" TEXT,
    "created_at" BIGINT NOT NULL,
    PRIMARY KEY ("effect_id")
);
CREATE INDEX "orch_effects_state_idx" ON "orch_effects" ("state");
CREATE TABLE "board_card_relations" (
    "card_id" TEXT NOT NULL,
    "related_card_id" TEXT NOT NULL,
    "kind" TEXT NOT NULL,
    PRIMARY KEY ("card_id", "related_card_id", "kind")
);
CREATE INDEX "board_card_relations_related_idx" ON "board_card_relations" ("related_card_id");
CREATE TABLE "board_card_links" (
    "card_id" TEXT NOT NULL,
    "kind" TEXT NOT NULL,
    "ref" TEXT NOT NULL,
    "role" TEXT,
    "created_at" BIGINT NOT NULL,
    PRIMARY KEY ("card_id", "kind", "ref")
);
CREATE INDEX "board_card_links_ref_idx" ON "board_card_links" ("kind", "ref");
CREATE TABLE "mailbox_messages" (
    "id" TEXT NOT NULL,
    "to_session_id" TEXT NOT NULL,
    "sender_session_id" TEXT,
    "sender_title" TEXT NOT NULL,
    "kind" TEXT NOT NULL,
    "text" TEXT NOT NULL,
    "hops" BIGINT NOT NULL,
    "created_at" BIGINT NOT NULL,
    "delivered_at" BIGINT,
    "state" TEXT NOT NULL,
    "held_reason" TEXT,
    "released" BOOLEAN NOT NULL,
    "sender_access" TEXT,
    PRIMARY KEY ("id")
);
CREATE INDEX "mailbox_messages_to_idx" ON "mailbox_messages" ("to_session_id", "state");
CREATE TABLE "flow_visits" (
    "id" TEXT NOT NULL,
    "run_id" TEXT NOT NULL,
    "seq" BIGINT NOT NULL,
    "state_id" TEXT NOT NULL,
    "status" TEXT NOT NULL,
    "visit_json" TEXT NOT NULL,
    PRIMARY KEY ("id")
);
CREATE UNIQUE INDEX "flow_visits_order_idx" ON "flow_visits" ("run_id", "seq");
CREATE TABLE "decision_vector_model" (
    "vectors" TEXT NOT NULL,
    "model" TEXT NOT NULL,
    "dims" BIGINT NOT NULL,
    PRIMARY KEY ("vectors")
);
CREATE TABLE "pilot_turns" (
    "session_id" TEXT NOT NULL,
    "seq" BIGINT NOT NULL,
    PRIMARY KEY ("session_id", "seq")
);
CREATE TABLE "boards" (
    "id" TEXT NOT NULL,
    "name" TEXT NOT NULL,
    "card_seq" BIGINT NOT NULL,
    "created_at" BIGINT NOT NULL,
    "updated_at" BIGINT NOT NULL,
    PRIMARY KEY ("id")
);
CREATE TABLE "board_fields" (
    "id" TEXT NOT NULL,
    "board_id" TEXT NOT NULL,
    "name" TEXT NOT NULL,
    "kind" TEXT NOT NULL,
    "options_json" TEXT,
    "position" BIGINT NOT NULL,
    PRIMARY KEY ("id")
);
CREATE INDEX "board_fields_board_idx" ON "board_fields" ("board_id", "position");
CREATE TABLE "sessions" (
    "id" TEXT NOT NULL,
    "cwd" TEXT NOT NULL,
    "harness" TEXT NOT NULL,
    "model" TEXT NOT NULL,
    "model_settings" TEXT NOT NULL,
    "runtime_mode" TEXT NOT NULL,
    "title" TEXT NOT NULL,
    "provider_session_id" TEXT,
    "blocks_json" TEXT NOT NULL,
    "created_at" BIGINT NOT NULL,
    "updated_at" BIGINT NOT NULL,
    "branch" TEXT,
    "context_used" BIGINT,
    "context_window" BIGINT,
    "archived" BOOLEAN NOT NULL,
    "worktree_cwd" TEXT,
    "has_user_message" BOOLEAN NOT NULL,
    "pinned" BOOLEAN NOT NULL,
    "linked_work_item_json" TEXT,
    "provider_account_id" TEXT,
    "worktree_removed" BOOLEAN NOT NULL,
    "is_draft" BOOLEAN NOT NULL,
    "automation_id" TEXT,
    "queued_messages_json" TEXT NOT NULL,
    "queue_status" TEXT,
    "sidebar_hidden" BOOLEAN NOT NULL,
    "inbox_ask" TEXT,
    PRIMARY KEY ("id")
);
CREATE TABLE "pilot_transcripts" (
    "session_id" TEXT NOT NULL,
    PRIMARY KEY ("session_id")
);
CREATE TABLE "board_labels" (
    "id" TEXT NOT NULL,
    "board_id" TEXT NOT NULL,
    "name" TEXT NOT NULL,
    "color" TEXT NOT NULL,
    "position" BIGINT NOT NULL,
    PRIMARY KEY ("id")
);
CREATE INDEX "board_labels_board_idx" ON "board_labels" ("board_id", "position");
CREATE TABLE "board_comments" (
    "id" TEXT NOT NULL,
    "card_id" TEXT NOT NULL,
    "body" TEXT NOT NULL,
    "author" TEXT NOT NULL,
    "created_at" BIGINT NOT NULL,
    "edited_at" BIGINT,
    PRIMARY KEY ("id")
);
CREATE INDEX "board_comments_card_idx" ON "board_comments" ("card_id", "created_at");
CREATE TABLE "decision_flags" (
    "id" BIGINT NOT NULL GENERATED BY DEFAULT AS IDENTITY,
    "entry" BIGINT NOT NULL,
    "session" BIGINT NOT NULL,
    "reason" TEXT NOT NULL,
    "created_at" BIGINT NOT NULL,
    "dismissed" BOOLEAN NOT NULL,
    PRIMARY KEY ("id")
);
CREATE INDEX "decision_flags_entry_idx" ON "decision_flags" ("entry", "dismissed");
CREATE TABLE "schema_migrations" (
    "version" BIGINT NOT NULL,
    "applied_at" BIGINT NOT NULL,
    PRIMARY KEY ("version")
);
CREATE TABLE "notes" (
    "id" TEXT NOT NULL,
    "slug" TEXT NOT NULL,
    "title" TEXT NOT NULL,
    "body" TEXT NOT NULL,
    "tags_json" TEXT NOT NULL,
    "source_session_id" TEXT,
    "source_cwd" TEXT,
    "slug_pending" BOOLEAN NOT NULL,
    "created_at" BIGINT NOT NULL,
    "updated_at" BIGINT NOT NULL,
    "content_kind" TEXT NOT NULL,
    "artifact_kind" TEXT,
    PRIMARY KEY ("id")
);
CREATE UNIQUE INDEX "index_notes_by_slug" ON "notes" ("slug");
CREATE TABLE "flows" (
    "id" TEXT NOT NULL,
    "definition_json" TEXT NOT NULL,
    "updated_at" BIGINT NOT NULL,
    PRIMARY KEY ("id")
);
CREATE TABLE "session_reminders" (
    "session_id" TEXT NOT NULL,
    "due_at" BIGINT NOT NULL,
    "fired_at" BIGINT,
    PRIMARY KEY ("session_id")
);
CREATE TABLE "review_drafts" (
    "run_id" TEXT NOT NULL,
    "automation_id" TEXT NOT NULL,
    "cwd" TEXT NOT NULL,
    "title" TEXT NOT NULL,
    "draft_json" TEXT NOT NULL,
    "status" TEXT NOT NULL,
    "created_at" BIGINT NOT NULL,
    "updated_at" BIGINT NOT NULL,
    PRIMARY KEY ("run_id")
);
CREATE TABLE "board_card_projects" (
    "card_id" TEXT NOT NULL,
    "project" TEXT NOT NULL,
    PRIMARY KEY ("card_id", "project")
);
CREATE TABLE "task_decisions" (
    "id" BIGINT NOT NULL GENERATED BY DEFAULT AS IDENTITY,
    "project" TEXT NOT NULL,
    "statement" TEXT NOT NULL,
    "why" TEXT NOT NULL,
    "created_at" BIGINT NOT NULL,
    "updated_at" BIGINT NOT NULL,
    "archived_at" BIGINT,
    "kind" TEXT NOT NULL,
    "status" TEXT NOT NULL,
    "scope" TEXT NOT NULL,
    "title" TEXT NOT NULL,
    "user_answer" TEXT,
    "session" BIGINT,
    "question_ref" TEXT,
    "user_turn" TEXT,
    "import_src" TEXT,
    "pinned" BOOLEAN NOT NULL,
    "supersedes" BIGINT,
    "replaced_by" BIGINT,
    "decided_at" BIGINT,
    PRIMARY KEY ("id")
);
CREATE INDEX "task_decisions_scope_status_idx" ON "task_decisions" ("scope", "status");
CREATE INDEX "task_decisions_replaced_by_idx" ON "task_decisions" ("replaced_by");
CREATE TABLE "workspace_snapshot" (
    "id" BIGINT NOT NULL,
    "snapshot_json" TEXT NOT NULL,
    "updated_at" BIGINT NOT NULL,
    PRIMARY KEY ("id")
);
CREATE TABLE "orch_events" (
    "seq" BIGINT NOT NULL GENERATED BY DEFAULT AS IDENTITY,
    "at" BIGINT NOT NULL,
    "kind" TEXT NOT NULL,
    "session_id" TEXT NOT NULL,
    "payload_json" TEXT NOT NULL,
    "command_id" TEXT,
    PRIMARY KEY ("seq")
);
CREATE INDEX "orch_events_session_idx" ON "orch_events" ("session_id");
CREATE TABLE "board_activity" (
    "id" TEXT NOT NULL,
    "board_id" TEXT NOT NULL,
    "card_id" TEXT,
    "kind" TEXT NOT NULL,
    "actor" TEXT NOT NULL,
    "from_column" TEXT,
    "to_column" TEXT,
    "detail" TEXT,
    "created_at" BIGINT NOT NULL,
    PRIMARY KEY ("id")
);
CREATE INDEX "board_activity_board_idx" ON "board_activity" ("board_id", "created_at");
CREATE INDEX "board_activity_card_idx" ON "board_activity" ("card_id", "created_at");
CREATE TABLE "board_templates" (
    "id" TEXT NOT NULL,
    "name" TEXT NOT NULL,
    "spec_json" TEXT NOT NULL,
    "created_at" BIGINT NOT NULL,
    PRIMARY KEY ("id")
);
CREATE TABLE "my_tasks" (
    "key" TEXT NOT NULL,
    "kind" TEXT NOT NULL,
    "project" TEXT NOT NULL,
    "origin" TEXT NOT NULL,
    "source_label" TEXT NOT NULL,
    "headline" TEXT NOT NULL,
    "request_json" TEXT NOT NULL,
    "asked_at" BIGINT NOT NULL,
    "status" TEXT NOT NULL,
    "answer" TEXT,
    "answer_json" TEXT,
    "closed_at" BIGINT,
    "decision_id" BIGINT,
    PRIMARY KEY ("key")
);
CREATE INDEX "my_tasks_closed_idx" ON "my_tasks" ("status", "closed_at");
CREATE INDEX "my_tasks_decision_idx" ON "my_tasks" ("decision_id");
CREATE TABLE "board_card_labels" (
    "card_id" TEXT NOT NULL,
    "label_id" TEXT NOT NULL,
    PRIMARY KEY ("card_id", "label_id")
);
CREATE INDEX "board_card_labels_label_idx" ON "board_card_labels" ("label_id");
CREATE TABLE "orch_commands" (
    "command_id" TEXT NOT NULL,
    "caller_session_id" TEXT NOT NULL,
    "kind" TEXT NOT NULL,
    "result_json" TEXT NOT NULL,
    "created_at" BIGINT NOT NULL,
    PRIMARY KEY ("command_id")
);
CREATE INDEX "orch_commands_caller_idx" ON "orch_commands" ("caller_session_id");
CREATE TABLE "in_flight_sessions" (
    "session_id" TEXT NOT NULL,
    "cwd" TEXT NOT NULL,
    "sort_index" BIGINT NOT NULL,
    PRIMARY KEY ("session_id")
);
CREATE TABLE "board_views" (
    "id" TEXT NOT NULL,
    "board_id" TEXT NOT NULL,
    "name" TEXT NOT NULL,
    "position" BIGINT NOT NULL,
    "spec_json" TEXT NOT NULL,
    "layout_json" TEXT NOT NULL,
    "created_at" BIGINT NOT NULL,
    "updated_at" BIGINT NOT NULL,
    PRIMARY KEY ("id")
);
CREATE INDEX "board_views_board_idx" ON "board_views" ("board_id", "position");
CREATE TABLE "board_subtasks" (
    "id" TEXT NOT NULL,
    "card_id" TEXT NOT NULL,
    "title" TEXT NOT NULL,
    "done" BOOLEAN NOT NULL,
    "position" BIGINT NOT NULL,
    PRIMARY KEY ("id")
);
CREATE INDEX "board_subtasks_card_idx" ON "board_subtasks" ("card_id", "position");
CREATE TABLE "board_card_meta" (
    "card_id" TEXT NOT NULL,
    "priority" BIGINT NOT NULL,
    "due_at" BIGINT,
    "start_at" BIGINT,
    "estimate_minutes" BIGINT,
    "archived_at" BIGINT,
    "completed_at" BIGINT,
    PRIMARY KEY ("card_id")
);
CREATE TABLE "automation_event_claims" (
    "automation_id" TEXT NOT NULL,
    "event_key" TEXT NOT NULL,
    "created_at" BIGINT NOT NULL,
    PRIMARY KEY ("automation_id", "event_key")
);