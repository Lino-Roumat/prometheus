import type { ReactNode } from 'react'
import type { Step } from '../types'
import type { Mood } from '../ui/Nano'
import { text } from '../text'

/** How the steps of one tool look. */
export interface Kind {
  /** Nano while it runs, and the words beside it. */
  mood: Mood
  now: (s: Step) => string
  /** The line under Nano while it runs, when it can say more than `now`. */
  doing?: (s: Step) => string
  /** The line once it has ended. */
  line: (s: Step) => string
  /** One line for several of them in a row, such as "Read 6 files". Without it each keeps its own. */
  together?: (steps: Step[]) => string
  /** What opens under the line. Null when there is nothing more to show. */
  more?: (s: Step) => ReactNode
}

/** What a step shows comes from its tool, and may be from an older Prometheus. */
export const value = (s: Step, name: string): unknown => (s.shown as Record<string, unknown> | null)?.[name]

/** What a step says before it changes the project: that it waits for another chat, or saves a copy first. */
export const beforeChange = (s: Step): string | null => (value(s, 'waits') ? text.agent.steps.waits : value(s, 'copying') ? text.agent.steps.copying : null)

export function field(s: Step, name: string): string | null {
  const v = value(s, name)
  return typeof v === 'string' && v ? v : null
}
