-- 1 for the chat a project opens on, which gives work to threads
ALTER TABLE chats ADD COLUMN main INTEGER NOT NULL DEFAULT 0;
CREATE UNIQUE INDEX one_main_chat ON chats (project_id) WHERE main = 1;
-- the chat it was branched off from
ALTER TABLE chats ADD COLUMN branch_of TEXT REFERENCES chats (id) ON DELETE SET NULL;
CREATE INDEX chats_by_origin ON chats (branch_of);

-- the message of the other chat this one is a copy of
ALTER TABLE messages ADD COLUMN copy_of TEXT REFERENCES messages (id) ON DELETE SET NULL;
CREATE INDEX messages_by_origin ON messages (copy_of);
-- who wrote a question, when it was not the person: 'job' for the main chat, 'results' for Prometheus
ALTER TABLE messages ADD COLUMN written_by TEXT;
-- the finished threads that come with a question, as JSON
ALTER TABLE messages ADD COLUMN brings TEXT;
-- what the person said in the main chat, for the thread that got a job from it, as JSON
ALTER TABLE messages ADD COLUMN said TEXT;

-- A job the main chat gave to a thread.
CREATE TABLE jobs (
  id         TEXT PRIMARY KEY,
  main_id    TEXT NOT NULL REFERENCES chats (id) ON DELETE CASCADE,
  thread_id  TEXT NOT NULL REFERENCES chats (id) ON DELETE CASCADE,
  -- 1 once its result went to the main chat
  brought    INTEGER NOT NULL DEFAULT 0,
  created_at INTEGER NOT NULL
) STRICT;
CREATE INDEX jobs_by_main ON jobs (main_id, brought);
CREATE INDEX jobs_by_thread ON jobs (thread_id);
