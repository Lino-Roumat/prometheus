// What the lists show: everything but what the person put away.

import type { State } from '../store'
import type { Chat } from '../types'

type Both = Pick<State, 'chats' | 'projects'>

/** Put away itself, or with its project. */
export const isAway = (s: Both, chat: Chat): boolean => chat.archived || s.projects.some((p) => p.id === chat.projectId && p.archived)

let known: (Both & { here: Both }) | null = null
/** The chats and projects for the lists, without what was put away. */
export function listed(s: State): Both {
  if (known?.chats !== s.chats || known.projects !== s.projects) {
    known = { chats: s.chats, projects: s.projects, here: { chats: s.chats.filter((c) => !isAway(s, c)), projects: s.projects.filter((p) => !p.archived) } }
  }
  return known.here
}
