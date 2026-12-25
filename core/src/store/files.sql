-- A model can change a file of a project. What the file said before stays, so that there is a way back.
-- When its words were last changed. Null for one that is as the person gave it.
ALTER TABLE files ADD COLUMN changed_at INTEGER;

CREATE TABLE file_versions (
  id         TEXT PRIMARY KEY,
  file_id    TEXT NOT NULL REFERENCES files (id) ON DELETE CASCADE,
  -- the answer that changed it. All its changes together are one step
  answer_id  TEXT NOT NULL,
  created_at INTEGER NOT NULL,
  -- what the file said before that
  text       TEXT NOT NULL
) STRICT;
CREATE INDEX file_versions_by_file ON file_versions (file_id);

-- What the person did in a file that runs, as `kept` has it for creations.
CREATE TABLE file_kept (
  file_id TEXT NOT NULL REFERENCES files (id) ON DELETE CASCADE,
  name    TEXT NOT NULL,
  value   TEXT NOT NULL,
  PRIMARY KEY (file_id, name)
) STRICT, WITHOUT ROWID;
