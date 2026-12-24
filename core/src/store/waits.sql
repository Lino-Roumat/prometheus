-- Whether a chat gave out jobs of which it has not heard, or a thread below it did. It has heard of a job when the
-- result was brought to it, and of one that did not finish when it wrote something after that ended.
(WITH RECURSIVE below (giver, thread) AS (
   SELECT main_id, thread_id FROM jobs WHERE main_id = chats.id AND brought = 0
   UNION SELECT j.main_id, j.thread_id FROM jobs j JOIN below ON j.main_id = below.thread WHERE j.brought = 0)
 SELECT EXISTS (
   SELECT 1 FROM below JOIN chats t ON t.id = below.thread JOIN messages last ON last.id = t.head
   WHERE last.state IN ('waiting', 'running', 'done')
      OR last.rowid > (SELECT m.rowid FROM chats g JOIN messages m ON m.id = g.head WHERE g.id = below.giver)))
