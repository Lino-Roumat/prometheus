import type { Chat, Project } from '../types'

/** The chats for lists of all chats. Threads that were given a job are only in their project: there would be
 *  no end to them. */
export const recent = (chats: Chat[]): Chat[] => chats.filter((c) => !c.parent || !c.projectId)

type Entry = { chat: Chat } | { project: Project }

/** What the sidebar lists, the newest first: chats, and each project once, where one of its chats was used last.
 *  What is pinned has a place of its own. */
export function entries(chats: Chat[], projects: Project[]): Entry[] {
  const there = new Set<string>()
  return chats.flatMap((chat): Entry[] => {
    const project = projects.find((p) => p.id === chat.projectId)
    if (!project) return chat.pinned ? [] : [{ chat }]
    if (project.pinned || there.has(project.id)) return []
    there.add(project.id)
    return [{ project }]
  })
}
