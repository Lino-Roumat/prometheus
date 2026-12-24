// Changing and deleting a chat, from wherever it is listed.

import { call } from '../host'
import { attempt, get, goTo, leave, openProject, putChat, refreshChats, set } from '../store'
import type { Chat } from '../types'

export async function changeChat(id: string, change: { title?: string; pinned?: boolean; projectId?: string; archived?: boolean }): Promise<Chat | null> {
  const chat = await attempt(call<Chat>('change_chat', { id, ...change }))
  if (chat) putChat(chat)
  return chat
}

/** Takes a chat off the screen. Whoever was in it goes on to its project. */
export function close({ id, projectId }: Chat) {
  leave((o) => o.chat.id === id)
  if (get().view === 'chat' && !get().open) projectId ? openProject(projectId) : goTo('home')
}

export async function deleteChat(chat: Chat) {
  close(chat)
  await attempt(call('delete_chat', { id: chat.id }))
  set({ busy: get().busy.filter((b) => b !== chat.id) })
  await refreshChats()
}
