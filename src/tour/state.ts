// Which tour is on, and when one begins by itself.

import { useSyncExternalStore } from 'react'
import { shell } from '../host'
import { attempt, get, saveSetting } from '../store'
import { seenUpdate } from '../updates/restart'
import { lead, same, where, type Where } from '../where'
import { tours, type Tour } from './tours'

const RELEASE = 'https://github.com/Lino-Roumat/prometheus/releases/tag/v'

let on: { tours: Tour[]; from: Where } | null = null
const watchers = new Set<() => void>()
function change(to: typeof on) {
  on = to
  watchers.forEach((w) => w())
}
export const useTour = () => useSyncExternalStore((w) => (watchers.add(w), () => watchers.delete(w)), () => on)

const newer = (a: string, b: string) => a.localeCompare(b, 'en', { numeric: true }) > 0

/** The tours of the versions that came after this one. */
export const since = (version: string | undefined, all = tours) => all.filter((t) => !version || newer(t.version, version))

export function takeTour(which = tours) {
  void seenUpdate()
  change({ tours: which, from: where() })
}

/** Ends it, where the person was when it began. */
export function endTour() {
  const from = on?.from
  change(null)
  if (from && !same(from, where())) void lead(from)
}

/** The whole notes of this version, on GitHub. */
export const readNotes = () => void attempt(shell('open_link', { url: RELEASE + get().version }))

/** Shows once what is new since the last version that was open here. */
export async function tourAfterUpdate() {
  const { ready, version, settings: { toured }, chats, projects } = get()
  if (!ready || (toured && !newer(version, toured))) return
  // noted first, so that nothing in a tour can come up again at every start
  await saveSetting({ toured: version })
  // to someone who has only just installed Prometheus, everything is new
  const fresh = !toured && !chats.length && !projects.length
  const missed = since(toured)
  if (!fresh && missed.length) takeTour(missed)
}
