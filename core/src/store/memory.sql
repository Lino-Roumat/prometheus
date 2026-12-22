-- What Prometheus remembers. A fact of a project is only used in that project, and goes with it.
CREATE TABLE memories (
  id         TEXT PRIMARY KEY,
  kind       TEXT NOT NULL CHECK (kind IN ('you', 'answers', 'project')),
  project_id TEXT REFERENCES projects (id) ON DELETE CASCADE,
  text       TEXT NOT NULL,
  -- where it was learned, NULL when that chat was deleted
  chat_id    TEXT REFERENCES chats (id) ON DELETE SET NULL,
  -- 1 when written on the Memory page instead
  by_person  INTEGER NOT NULL,
  -- when a chat last said it, or the person added it
  learned_at INTEGER NOT NULL,
  CHECK ((kind = 'project') = (project_id IS NOT NULL))
) STRICT;
CREATE INDEX memories_by_project ON memories (project_id);

-- What was learned after an answer, so it can be shown there and undone.
CREATE TABLE memory_steps (
  id         INTEGER PRIMARY KEY,
  message_id TEXT NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
  act        TEXT NOT NULL CHECK (act IN ('saved', 'changed', 'forgot')),
  -- 'settled': the fact was changed again or deleted since, so there is nothing left to undo here
  state      TEXT NOT NULL DEFAULT 'open' CHECK (state IN ('open', 'undone', 'settled')),
  memory_id  TEXT NOT NULL,
  project_id TEXT REFERENCES projects (id) ON DELETE CASCADE,
  -- the fact as it was, only kept while it can be undone
  before     TEXT
) STRICT;
CREATE INDEX memory_steps_by_message ON memory_steps (message_id);
CREATE INDEX memory_steps_by_memory ON memory_steps (memory_id);

-- 1 once a question was looked at for something to remember. Questions from before Memory are left alone.
ALTER TABLE messages ADD COLUMN learned INTEGER NOT NULL DEFAULT 0;
UPDATE messages SET learned = 1;

-- how many facts did not fit in the model's memory for this answer
ALTER TABLE messages ADD COLUMN facts_left INTEGER NOT NULL DEFAULT 0;
