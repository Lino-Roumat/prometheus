CREATE TABLE chats (
  id         TEXT PRIMARY KEY,
  title      TEXT NOT NULL,
  -- 1 once the person has chosen the name, so it is never replaced
  named      INTEGER NOT NULL DEFAULT 0,
  pinned     INTEGER NOT NULL DEFAULT 0,
  model      TEXT,
  effort     TEXT NOT NULL,
  -- the last message of the version of the chat on screen
  head       TEXT,
  created_at INTEGER NOT NULL,
  updated_at INTEGER NOT NULL
) STRICT;
CREATE INDEX chats_by_time ON chats (updated_at DESC);

-- A chat is a tree. Editing a question or trying again adds a branch, so nothing is ever overwritten.
CREATE TABLE messages (
  id          TEXT PRIMARY KEY,
  chat_id     TEXT NOT NULL REFERENCES chats (id) ON DELETE CASCADE,
  parent_id   TEXT REFERENCES messages (id) ON DELETE CASCADE,
  role        TEXT NOT NULL CHECK (role IN ('user', 'assistant')),
  body        TEXT NOT NULL DEFAULT '',
  thinking    TEXT NOT NULL DEFAULT '',
  state       TEXT NOT NULL CHECK (state IN ('done', 'waiting', 'running', 'stopped', 'interrupted', 'failed')),
  problem     TEXT,
  model       TEXT,
  model_name  TEXT,
  place       TEXT,
  thinking_ms INTEGER,
  total_ms    INTEGER,
  -- how many earlier messages did not fit in the model's memory for this answer
  left_out    INTEGER NOT NULL DEFAULT 0,
  created_at  INTEGER NOT NULL
) STRICT;
CREATE INDEX messages_by_chat ON messages (chat_id);
CREATE INDEX messages_by_parent ON messages (parent_id);

CREATE TABLE files (
  id   TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('image', 'text')),
  mime TEXT NOT NULL,
  size INTEGER NOT NULL,
  -- the words in it, for documents and code
  text TEXT,
  -- the picture itself, for images
  data BLOB
) STRICT;

CREATE TABLE message_files (
  message_id TEXT NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
  file_id    TEXT NOT NULL REFERENCES files (id),
  position   INTEGER NOT NULL,
  PRIMARY KEY (message_id, file_id)
) STRICT;

CREATE TABLE settings (
  key   TEXT PRIMARY KEY,
  value TEXT NOT NULL
) STRICT;

-- Online services, and servers added by hand. Apps on this PC are found again each time.
CREATE TABLE services (
  id         TEXT PRIMARY KEY,
  kind       TEXT NOT NULL,
  name       TEXT NOT NULL,
  url        TEXT NOT NULL,
  created_at INTEGER NOT NULL
) STRICT;

-- The models of a service that the person put in their list, kept with what we know about each.
CREATE TABLE chosen_models (
  service_id TEXT NOT NULL REFERENCES services (id) ON DELETE CASCADE,
  model_id   TEXT NOT NULL,
  about      TEXT NOT NULL,
  PRIMARY KEY (service_id, model_id)
) STRICT;

CREATE TABLE favourites (model TEXT PRIMARY KEY) STRICT;

CREATE VIRTUAL TABLE words USING fts5 (
  body, chat_id UNINDEXED, message_id UNINDEXED,
  tokenize = "unicode61 remove_diacritics 2"
);
