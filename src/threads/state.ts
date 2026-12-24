// What can be done with threads and branches.

import { call } from '../host'
import { attempt, goTo, openProject, refreshChats, set, show } from '../store'
import { text } from '../text'
import type { Chat, OpenChat } from '../types'

/** What a conversation is called in the lists. The main chat bears the name of its project, which is there already. */
export const nameOf = (c: Chat): string => (c.main ? text.threads.main : c.title)

/** A new chat with everything up to this answer. */
export async function branch(messageId: string) {
  const open = await attempt(call<OpenChat>('branch', { id: messageId }))
  if (!open) return
  show(open)
  await refreshChats()
}

/** An empty message box for a chat of its own in the project. */
export function newThread(projectId: string) {
  goTo('home')
  set({ projectId })
}

/** The next question begins a new main chat. The old one goes on as a thread. */
export async function endMain(projectId: string) {
  if (!(await attempt(call('end_main', { id: projectId, title: text.threads.until(new Date()) }).then(() => true)))) return
  await refreshChats()
  openProject(projectId)
}
