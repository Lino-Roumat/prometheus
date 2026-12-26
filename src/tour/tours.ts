// What is new in each version, the newest first. How to add one: ARCHITECTURE.md, "The tour of a version".

import type { ComponentType } from 'react'
import type { View } from '../store'
import { text } from '../text'
import { Tried } from './max'
import { Goes } from './deleting'
import { Listed, Online } from './filing'
import { Shared } from './sharing'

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
  { version: '1.23.0', stops: [
    { words: t.links.shared, picture: Shared },
    { words: t.links.plus, go: 'home', at: 'plus' },
  ] },
  { version: '1.22.0', stops: [
    { words: t.projects.all, picture: Goes },
  ] },
  { version: '1.21.3', stops: [
    { words: t.files.online, picture: Online },
    { words: t.files.history, picture: Listed },
    { words: t.max.units, picture: Tried },
  ] },
]
