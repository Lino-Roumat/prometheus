// Where the person is in the app, and the way back there.

import { get, goTo, openChat, openProject, type View } from './store'
import { newThread } from './threads/state'

export interface Where {
  view: View
  /** The chat or project that is open there. */
  id: string | null
}

export function where(): Where {
  const s = get()
  return { view: s.view, id: s.projectId ?? s.open?.chat.id ?? null }
}

export const same = (a: Where, b: Where) => a.view === b.view && a.id === b.id

export async function lead(to: Where) {
  if (to.view === 'chat') await openChat(to.id!)
  else if (to.view === 'project') openProject(to.id!)
  else if (to.view === 'home' && to.id) newThread(to.id)
  else goTo(to.view)
}
