-- the folder on this PC where the project's own files are
ALTER TABLE projects ADD COLUMN folder TEXT;

-- What an answer changed in that folder, so it can be shown and undone.
CREATE TABLE changes (
  message_id TEXT PRIMARY KEY REFERENCES messages (id) ON DELETE CASCADE,
  -- the copy made before it, see core/src/agent/undo
  task       TEXT NOT NULL,
  folder     TEXT NOT NULL,
  -- NULL while the answer is being written
  about      TEXT
) STRICT;
