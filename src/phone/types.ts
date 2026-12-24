// What the core says about phones. They mirror the Rust ones in phone/src.

import type { Problem } from '../types'

/** A phone that may use this Prometheus. */
export interface Phone {
  id: string
  name: string
  since: number
  /** It has Prometheus open right now. */
  here: boolean
  /** It has the app. Those that were added before there was one don't. */
  app: boolean
}

/** How far phones can get, see phone/src/link.rs. */
export type Reach =
  | { state: 'off' | 'starting' | 'ready' }
  | { state: 'trouble'; problem: Problem }

export interface Phones {
  on: boolean
  awake: boolean
  running: boolean
  reach: Reach
  phones: Phone[]
  /** A code is waiting to be scanned. */
  adding: boolean
}

/** What a new phone scans, as a drawing. */
export interface PhoneCode {
  url: string
  size: number
  path: string
  /** In seconds. */
  lasts: number
}
