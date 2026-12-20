CREATE TABLE "timeline_entries" (
    "id" INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    "card" TEXT NOT NULL,
    "kind" TEXT NOT NULL,
    "author" TEXT NOT NULL,
    "body" TEXT NOT NULL,
    "at" INTEGER NOT NULL
);
-- #[toasty::breakpoint]
CREATE INDEX "timeline_entries_card_at_idx" ON "timeline_entries" ("card", "at");
-- #[toasty::breakpoint]
CREATE TABLE "chat_sessions" (
    "id" TEXT NOT NULL,
    "card" TEXT NOT NULL,
    "admin" TEXT NOT NULL,
    "revision" INTEGER NOT NULL,
    "created_at" INTEGER NOT NULL,
    PRIMARY KEY ("id")
);
-- #[toasty::breakpoint]
CREATE UNIQUE INDEX "index_chat_sessions_by_card" ON "chat_sessions" ("card");
-- #[toasty::breakpoint]
CREATE TABLE "chat_session_members" (
    "id" INTEGER NOT NULL PRIMARY KEY AUTOINCREMENT,
    "session" TEXT NOT NULL,
    "user" TEXT NOT NULL
);
-- #[toasty::breakpoint]
CREATE UNIQUE INDEX "chat_session_members_session_user_idx" ON "chat_session_members" ("session", "user");
-- #[toasty::breakpoint]
CREATE INDEX "index_chat_session_members_by_session" ON "chat_session_members" ("session");
