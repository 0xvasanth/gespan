-- Toasty 0.12 records the SQLite auto-increment keys of graph_nodes,
-- graph_edges and graph_runs as I64; 0.11 wrote I32 for the same
-- i64 fields. Both are INTEGER PRIMARY KEY AUTOINCREMENT, so the tables are
-- unchanged and this migration only advances the snapshot. The table rebuild
-- toasty-migrate generated would also have dropped their secondary indexes.
-- Toasty refuses a comment-only migration, hence the no-op.
SELECT 1 WHERE 0;
