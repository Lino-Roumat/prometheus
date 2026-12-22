-- What a model did with tools while it wrote an answer.
CREATE TABLE steps (
  id          TEXT PRIMARY KEY,
  message_id  TEXT NOT NULL REFERENCES messages (id) ON DELETE CASCADE,
  position    INTEGER NOT NULL,
  -- steps with the same number were asked for at the same time
  round       INTEGER NOT NULL,
  tool        TEXT NOT NULL,
  -- what the model wrote, as JSON
  inputs      TEXT NOT NULL,
  -- waiting, running, asking, done, failed, refused, stopped
  state       TEXT NOT NULL,
  -- what the screen shows of it, as JSON. Each tool has its own form
  shown       TEXT NOT NULL DEFAULT 'null',
  -- what later questions tell the model about it
  result      TEXT NOT NULL DEFAULT '',
  -- how much of the answer and of the thinking was there before it, counted the way JavaScript does
  body_at     INTEGER NOT NULL,
  thinking_at INTEGER NOT NULL,
  total_ms    INTEGER
) STRICT;
CREATE INDEX steps_by_message ON steps (message_id, position);
