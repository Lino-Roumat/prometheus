// What is new in each version, the newest first. How to add one: ARCHITECTURE.md, "The tour of a version".

import type { ComponentType } from 'react'
import type { View } from '../store'
import { text } from '../text'
import { Pointing, Quick } from './changes'
import { Doing, Playing, Tidying, Unpacking } from './doing'
import { Aside, Deeper, Page, SideBySide } from './overview'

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
  { version: '1.17.0', stops: [
    { words: t.doing.ask, picture: Doing },
    { words: t.doing.sure, picture: Tidying },
    { words: t.doing.play, picture: Playing },
    { words: t.doing.unpack, picture: Unpacking },
  ] },
  { version: '1.16.0', stops: [
    { words: t.changes.point, picture: Pointing },
    { words: t.changes.quick, picture: Quick },
  ] },
  { version: '1.15.0', stops: [
    { words: t.overview.page, picture: Page },
    { words: t.overview.deeper, picture: Deeper },
    { words: t.overview.beside, picture: SideBySide },
    { words: t.overview.aside, picture: Aside },
  ] },
]
