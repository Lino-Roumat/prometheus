import { unsentWords } from '../chat/drafts'
import { asProblem, call } from '../host'
import { now } from '../phone/door'
import { openBeside } from '../split/state'
import { attempt, get, notify, openChat, saveSetting, set, useApp, watch } from '../store'

/** Closes Prometheus for the version that is ready, from the PC or from a phone. It opens again by itself. */
export async function restart() {
  const { update } = get()
  if (update.state !== 'ready') return
  set({ update: { ...update, state: 'leaving' } })
  try {
    await call('install_update')
  } catch (e) {
    // the PC can be gone before its answer reached this phone: once it is back, it says how things are
    if (asProblem(e).code === 'pc_away') return now()
    notify(e)
    if (get().update.state === 'leaving') set({ update })
  }
}

export const useLeaving = () => useApp((s) => s.update.state === 'leaving')

let leaving = false
// every screen hears that Prometheus closes, whoever asked for it, and notes where the person is
watch(() => {
  const { update, open, split, version } = get()
  if (leaving === (update.state === 'leaving')) return
  leaving = !leaving
  void saveSetting({ back: leaving ? { from: version, chat: open?.chat.id ?? null, beside: split.map((o) => o.chat.id), words: unsentWords() } : null })
})

/** The person knows how the last update went. */
export async function seenUpdate() {
  const { update } = get()
  if (!update.went) return
  set({ update: { ...update, went: null } })
  await attempt(call('seen_update'))
}

/** After an update: back to the chat that was open before it. */
export async function comeBack() {
  const { ready, version, update, settings: { back } } = get()
  if (!ready || !back) return
  void saveSetting({ back: null })
  // on a phone too, when it was already read on the PC
  if (back.from && back.from !== version && !update.went) set({ update: { ...update, went: { version, well: true } } })
  const there = (id: string) => get().chats.some((c) => c.id === id)
  if (!back.chat || !there(back.chat)) return
  for (const id of (back.beside ?? []).filter(there)) await openBeside(id)
  await openChat(back.chat)
}
