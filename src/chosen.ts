// Which model answers, how much it thinks, and whether it may search the web.

import { call } from './host'
import { mainOf } from './projects/state'
import { attempt, get, putChat, saveSetting, set, type State } from './store'
import type { Chat, Effort, Model } from './types'

/** The chat the next question goes to, when there is one. On the page of a project that is its main chat. */
const asked = (s: State): Chat | undefined => s.open?.chat ?? (s.view === 'project' ? mainOf(s, s.projectId) : undefined)

export const allModels = (s: State): Model[] => s.sources?.flatMap((x) => x.models) ?? []

/** The model for the open chat, or for the one about to start. */
export function chosenModel(s: State): Model | null {
  const all = allModels(s)
  const find = (key?: string | null) => all.find((m) => m.key === key)
  const chat = asked(s)
  if (chat) return find(chat.model) ?? null
  // a project goes on with the model last used in it, so its files don't go anywhere new by surprise
  const last = s.projectId ? s.chats.find((c) => c.projectId === s.projectId && find(c.model)) : null
  return find(s.newModel) ?? find(last?.model) ?? usualModel(s)
}

/** The model for new chats: the one chosen in Settings, or the one most likely to answer at once. */
export function usualModel(s: State): Model | null {
  const all = allModels(s)
  return all.find((m) => m.key === s.settings.model) ?? all.find((m) => m.loaded) ?? all[0] ?? null
}

export const chosenEffort = (s: State): Effort => asked(s)?.effort ?? s.newEffort ?? s.settings.effort ?? 'medium'

/** Whether the model may search the web in the open chat, or in the one about to start. */
export const webOn = (s: State): boolean => asked(s)?.web ?? s.newWeb ?? s.settings.web ?? true

/** What there is to choose for a model. With Max it goes over a question again and again, which any model on this PC
 *  can do. Online that would use up the free requests of a day, or cost what forty answers cost. */
export const offered = (m: Model): Effort[] => (m.place === 'local' ? [...(m.efforts.length ? m.efforts : ['off' as const]), 'max'] : m.efforts)

/** The closest effort a model offers, the same way the core decides it. */
export function nearestEffort(m: Model, wanted: Effort): Effort | null {
  const e = m.efforts
  if (wanted === 'max' && m.place === 'local') return 'max'
  if (!e.length) return m.place === 'local' ? 'off' : null
  if (e.includes(wanted)) return wanted
  if (wanted === 'max') return e[e.length - 1]!
  if (wanted === 'off') return e[0]!
  return e.includes('on') ? 'on' : e.includes('medium') ? 'medium' : e[e.length - 1]!
}

export async function choose(change: { model?: string; effort?: Effort; web?: boolean }) {
  const there = asked(get())
  if (there) {
    const chat = await attempt(call<Chat>('change_chat', { id: there.id, ...change }))
    if (chat) putChat(chat)
    return
  }
  if (change.model) set({ newModel: change.model })
  if (change.effort) set({ newEffort: change.effort })
  if (change.web !== undefined) set({ newWeb: change.web })
  // the first choice ever becomes the usual one
  if (change.model && !get().settings.model) await saveSetting({ model: change.model })
}

export async function favourite(id: string, on: boolean) {
  set({ favourites: on ? [...get().favourites, id] : get().favourites.filter((f) => f !== id) })
  await attempt(call('favourite', { id, on }))
}
