-- What was brought into a chat from somewhere else. Its words are a file, as they were at that moment, so they stay
-- when the place they came from is gone.
CREATE TABLE links (
  file_id     TEXT PRIMARY KEY REFERENCES files (id) ON DELETE CASCADE,
  -- one of the two says what it was: something a model made, or a conversation. Neither has to be there any more
  creation_id TEXT,
  chat_id     TEXT,
  -- the answer a creation was first made in, which is the beginning of its id
  answer_id   TEXT,
  -- what the screen knows of a creation, see src/panel/find.ts
  kind        TEXT NOT NULL DEFAULT '',
  language    TEXT NOT NULL DEFAULT '',
  -- "changed" is a new version of the creation, for every chat. "undone" is one that was taken back
  act         TEXT NOT NULL CHECK (act IN ('brought', 'changed', 'undone')),
  -- a model on this PC wrote some of it
  local       INTEGER NOT NULL,
  created_at  INTEGER NOT NULL,
  CHECK ((creation_id IS NULL) <> (chat_id IS NULL))
) STRICT;
CREATE INDEX links_by_creation ON links (creation_id);
CREATE INDEX links_by_answer ON links (answer_id);
