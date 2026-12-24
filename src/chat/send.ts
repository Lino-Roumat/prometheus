import { call } from '../host'
import { chosenEffort, webOn } from '../chosen'
import { answered, get, refreshChats } from '../store'
import type { Model, OpenChat } from '../types'

/** Sends a question and shows the chat it is in, which it returns. Fails when nothing was sent. */
export async function send(q: { chatId?: string; projectId?: string; main?: boolean; text: string; files?: string[]; model: Model }): Promise<OpenChat> {
  const open = await call<OpenChat>('ask', {
    chatId: q.chatId ?? null, projectId: q.projectId ?? null, main: !!q.main, text: q.text, files: q.files ?? [], model: q.model.key, effort: chosenEffort(get()), web: webOn(get()),
  })
  answered(open)
  void refreshChats()
  return open
}
