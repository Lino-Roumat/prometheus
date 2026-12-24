// What is new in each version, the newest first. How to add one: ARCHITECTURE.md, "The tour of a version".

import type { ComponentType } from 'react'
import type { View } from '../store'
import { text } from '../text'
import { Aside, Deeper, Page, SideBySide } from './overview'
import { Branching, Proposed, Working } from './projects'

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
  { version: '1.15.0', stops: [
    { words: t.overview.page, picture: Page },
    { words: t.overview.deeper, picture: Deeper },
    { words: t.overview.beside, picture: SideBySide },
    { words: t.overview.aside, picture: Aside },
  ] },
  { version: '1.14.0', stops: [
    { words: t.itself, go: 'settings', at: 'tour' },
  ] },
  { version: '1.13.0', stops: [
    { words: t.projects.main, go: 'projects', at: 'projects' },
    { words: t.projects.start, picture: Proposed },
    { words: t.projects.results, picture: Working },
    { words: t.projects.branch, picture: Branching },
  ] },
]
