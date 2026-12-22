-- 1 when the model may search the web in this chat, chosen with the globe in the message box
ALTER TABLE chats ADD COLUMN web INTEGER NOT NULL DEFAULT 1;
