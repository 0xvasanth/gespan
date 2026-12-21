CREATE TABLE "review_signals" (
    "id" TEXT NOT NULL,
    "repo" TEXT NOT NULL,
    "text" TEXT NOT NULL,
    "sources_json" TEXT NOT NULL,
    "state" TEXT NOT NULL,
    "created_at" INTEGER NOT NULL,
    "updated_at" INTEGER NOT NULL,
    PRIMARY KEY ("id")
);
-- #[toasty::breakpoint]
CREATE INDEX "review_signals_repo_idx" ON "review_signals" ("repo");
-- #[toasty::breakpoint]
CREATE TABLE "review_learning_events" (
    "id" INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    "repo" TEXT NOT NULL,
    "at" INTEGER NOT NULL,
    "kind" TEXT NOT NULL,
    "what" TEXT NOT NULL,
    "source" TEXT NOT NULL
);
-- #[toasty::breakpoint]
CREATE INDEX "review_learning_events_repo_idx" ON "review_learning_events" ("repo", "at");
