import type { Chat } from '../types'

/** The chats for lists of all chats. Threads that were given a job are only in their project: there would be
 *  no end to them. */
export const recent = (chats: Chat[]): Chat[] => chats.filter((c) => !c.given || !c.projectId)
