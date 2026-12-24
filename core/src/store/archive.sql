-- Put away by the person: kept as it is, but left out of every list until it is brought back.
ALTER TABLE chats ADD COLUMN archived INTEGER NOT NULL DEFAULT 0;
-- its chats go with it, without being marked themselves
ALTER TABLE projects ADD COLUMN archived INTEGER NOT NULL DEFAULT 0;

-- 1 when the person deleted a creation. The answer it is in stays, so this is what keeps it out of the lists.
ALTER TABLE creations ADD COLUMN deleted INTEGER NOT NULL DEFAULT 0;
