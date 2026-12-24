// What the person put away: chats, projects and creations. It is out of the lists, and still found by a search.

import { saveProject } from '../projects/state'
import { changeChat, close } from '../sidebar/change'
import { get, goTo, set } from '../store'
import type { Chat, Project } from '../types'

/** Says for a while that something was put away. */
function tell(name: string, back: () => void) {
  const putAway = { name, back }
  set({ putAway })
  setTimeout(() => get().putAway === putAway && set({ putAway: null }), 12_000)
}

export async function archiveChat(chat: Chat, archived = true) {
  if (!(await changeChat(chat.id, { archived })) || !archived) return
  close(chat)
  tell(chat.title, () => void archiveChat(chat, false))
}

export async function archiveProject(p: Project, archived = true) {
  if (!(await saveProject(p.id, { archived })) || !archived) return
  if (get().projectId === p.id) goTo('projects')
  tell(p.name, () => void archiveProject(p, false))
}

/** `mark` keeps it, and shows it in the list that is open. */
export function archiveCreation(name: string, mark: (hidden: boolean) => Promise<void>) {
  void mark(true).then(() => tell(name, () => void mark(false)))
}
