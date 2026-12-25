// What belongs to the phone and not to the PC: how Prometheus looks on it, and where the person is while the PC
// restarts for a new version.

import type { Settings } from '../types'
import { onPhone } from './on'

const LOOK = 'look'
/** Gone when the app is closed, because it holds words that were not sent: nothing written stays on a phone. */
const BACK = 'back'
const OWN = ['theme', 'size', 'animate', 'expandWork'] as const
type Look = Pick<Settings, (typeof OWN)[number]>

const look = (): Look => JSON.parse(localStorage.getItem(LOOK) ?? '{}')
const back = (): Settings['back'] => JSON.parse(sessionStorage.getItem(BACK) ?? 'null')

/** The settings of the PC, with what this phone has of its own. */
export function withOwn(s: Settings): Settings {
  if (!onPhone) return s
  const { theme: _t, size: _s, animate: _a, expandWork: _e, ...rest } = s
  return { ...rest, ...look(), back: back() }
}

/** Keeps what belongs to this phone and returns what the PC should save. */
export function keepOwn(change: Settings): Settings {
  if (!onPhone) return change
  const { back, ...others } = change
  if ('back' in change) sessionStorage.setItem(BACK, JSON.stringify(back ?? null))
  const all = Object.entries(others)
  const own = all.filter(([key]) => (OWN as readonly string[]).includes(key))
  if (own.length) localStorage.setItem(LOOK, JSON.stringify({ ...look(), ...Object.fromEntries(own) }))
  return Object.fromEntries(all.filter((one) => !own.includes(one)))
}
