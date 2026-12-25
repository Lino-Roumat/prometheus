// What is new in each version, the newest first. How to add one: ARCHITECTURE.md, "The tour of a version".

import type { ComponentType } from 'react'
import type { View } from '../store'
import { text } from '../text'
import { Busy, Levels, Tried } from './max'
import { Changed, Continued, Listed } from './filing'

const t = text.tour

export interface Stop {
  /** Its title, and a sentence or two. */
  words: readonly [string, string]
  /** The page it opens. */
  go?: Exclude<View, 'chat' | 'project'>
  /** The part of the app it points at: the one with this name in `data-tour`. */
  at?: string
  /** What it shows when the part isn't there for everybody. Made of the app's own parts. */
  picture?: ComponentType
}

export interface Tour {
  version: string
  stops: Stop[]
}

export const tours: Tour[] = [
  { version: '1.21.1', stops: [
    { words: t.files.read, picture: Listed },
  ] },
  { version: '1.21.0', stops: [
    { words: t.max.more, picture: Levels },
    { words: t.max.tries, picture: Tried },
    { words: t.max.time, picture: Busy },
  ] },
  { version: '1.20.0', stops: [
    { words: t.filing.ask, picture: Changed },
    { words: t.filing.open, picture: Listed },
    { words: t.filing.anew, picture: Continued },
  ] },
]
