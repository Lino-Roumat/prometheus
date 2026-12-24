import { unsentWords } from '../chat/drafts'
import { shell } from '../host'
import { openBeside } from '../split/state'
import { attempt, get, openChat, saveSetting, set } from '../store'
import type { Update } from '../types'

/** Closes Prometheus for the version that is ready. It opens again by itself, where the person was. */
export async function restart() {
  if (get().restarting) return
  set({ restarting: true })
  await saveSetting({ back: { chat: get().open?.chat.id ?? null, beside: get().split.map((o) => o.chat.id), words: unsentWords() } })
  const closing = await attempt(shell('install_update').then(() => true))
  if (closing) return
  await saveSetting({ back: null })
  set({ restarting: false })
}

/** The person knows how the last update went. */
export async function seenUpdate() {
  const { update } = get()
  if (!update?.went) return
  set({ update: { ...update, went: null } })
  await attempt(shell('seen_update'))
}

/** Asks how the last update went, and goes back to the chat that was open before it. */
export async function comeBack() {
  set({ update: await attempt(shell<Update | null>('update')) })
  const { back } = get().settings
  if (!back) return
  void saveSetting({ back: null })
  const there = (id: string) => get().chats.some((c) => c.id === id)
  if (!back.chat || !there(back.chat)) return
  for (const id of (back.beside ?? []).filter(there)) await openBeside(id)
  await openChat(back.chat)
}
