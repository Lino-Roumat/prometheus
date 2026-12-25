import { onPhone } from '../phone/on'
import { drafts, unsentWords } from '../chat/drafts'
import { asProblem, call } from '../host'
import { now } from '../phone/door'
import { openBeside } from '../split/state'
import { attempt, get, notify, openChat, saveSetting, set, useApp, watch } from '../store'

const attached = () => [...drafts.values()].some((d) => d.files.length > 0)

/** Closes Prometheus for the version that is ready, from the PC or from a phone. It opens again by itself. */
export async function restart() {
  const { update } = get()
  if (update.state !== 'ready') return
  if (attached()) return notify({ code: 'update_files' })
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

let saving: string | null = null
let written = Promise.resolve()
// The PC must acknowledge this specific restart, even if a phone requested it.
watch(() => {
  const { update, open, split, version } = get()
  const next = update.state === 'leaving' ? (onPhone ? 'phone' : update.request ?? 'pending') : null
  if (saving === next) return
  saving = next
  const back = { from: version, chat: open?.chat.id ?? null, beside: split.map((o) => o.chat.id), words: unsentWords() }
  if (onPhone) return void saveSetting({ back: next ? back : null })
  // Keep the first snapshot and cleanup ordered with the acknowledged write.
  const snapshot = update.state === 'leaving' ? { ...back, request: update.request, attachments: attached() } : null
  written = written.then(() => saveSetting({ back: snapshot })).catch(notify)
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
