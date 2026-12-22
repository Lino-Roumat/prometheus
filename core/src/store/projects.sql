CREATE TABLE projects (
  id           TEXT PRIMARY KEY,
  name         TEXT NOT NULL,
  -- one line shown under the name
  about        TEXT NOT NULL DEFAULT '',
  instructions TEXT NOT NULL DEFAULT '',
  icon         TEXT NOT NULL,
  colour       TEXT NOT NULL,
  pinned       INTEGER NOT NULL DEFAULT 0,
  created_at   INTEGER NOT NULL,
  updated_at   INTEGER NOT NULL
) STRICT;

CREATE TABLE project_files (
  project_id TEXT NOT NULL REFERENCES projects (id) ON DELETE CASCADE,
  file_id    TEXT NOT NULL REFERENCES files (id),
  created_at INTEGER NOT NULL,
  PRIMARY KEY (project_id, file_id)
) STRICT;

-- a chat outlives its project
ALTER TABLE chats ADD COLUMN project_id TEXT REFERENCES projects (id) ON DELETE SET NULL;
CREATE INDEX chats_by_project ON chats (project_id);

-- what the model could not read of the project's files for this answer
ALTER TABLE messages ADD COLUMN files_left TEXT;
