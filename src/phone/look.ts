// How Prometheus looks on a phone belongs to the phone. Everything else is the same as on the PC.

import type { Settings } from '../types'
import { onPhone } from './on'

const PLACE = 'look'
const OWN = ['theme', 'size', 'animate', 'expandWork'] as const
type Look = Pick<Settings, (typeof OWN)[number]>

const read = (): Look => JSON.parse(localStorage.getItem(PLACE) ?? '{}')

/** The settings of the PC, with the look of this phone. */
export function withOwnLook(s: Settings): Settings {
  if (!onPhone) return s
  const { theme: _t, size: _s, animate: _a, expandWork: _e, ...rest } = s
  return { ...rest, ...read() }
}

/** Keeps what belongs to this phone and returns what the PC should save. */
export function keepLook(change: Settings): Settings {
  if (!onPhone) return change
  const all = Object.entries(change)
  const own = all.filter(([key]) => (OWN as readonly string[]).includes(key))
  if (own.length) localStorage.setItem(PLACE, JSON.stringify({ ...read(), ...Object.fromEntries(own) }))
  return Object.fromEntries(all.filter((one) => !own.includes(one)))
}
