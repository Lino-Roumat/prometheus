-- What a chat's answers can't hold about something a model made: what the person did in it, and how they
-- want it listed. Only there once one of these was needed.
CREATE TABLE creations (
  -- the answer its first version is in, and where in that answer it begins
  id      TEXT PRIMARY KEY,
  chat_id TEXT NOT NULL REFERENCES chats (id) ON DELETE CASCADE,
  pinned  INTEGER NOT NULL DEFAULT 0,
  -- left out of the page of all creations
  hidden  INTEGER NOT NULL DEFAULT 0
) STRICT;
CREATE INDEX creations_by_chat ON creations (chat_id);

CREATE TABLE kept (
  creation_id TEXT NOT NULL REFERENCES creations (id) ON DELETE CASCADE,
  name        TEXT NOT NULL,
  value       TEXT NOT NULL,
  PRIMARY KEY (creation_id, name)
) STRICT, WITHOUT ROWID;
