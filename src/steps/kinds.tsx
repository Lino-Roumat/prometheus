// How the steps of each tool look. A tool without an entry here is shown by the `title` and `detail`
// it gives.

import type { ReactNode } from 'react'
import { text } from '../text'
import type { Step } from '../types'
import type { Mood } from '../ui/Nano'
import { readPage, webSearch } from '../web/kinds'

export interface Kind {
  /** Nano while it runs, and the words beside it. */
  mood: Mood
  now: (s: Step) => string
  /** The line under Nano, once it runs or has ended. */
  line: (s: Step) => string
  /** One line for several of them in a row, such as "Read 6 files". Without it each keeps its own. */
  together?: (steps: Step[]) => string
  /** What opens under the line. Null when there is nothing more to show. */
  more?: (s: Step) => ReactNode
}

const t = text.steps

const plain: Kind = {
  mood: 'run',
  now: (s) => field(s, 'title') ?? t.working,
  line: (s) => field(s, 'title') ?? (s.state === 'failed' ? t.failed : t.worked),
  more: (s) => field(s, 'detail'),
}

/** By the name of the tool. */
const kinds: Record<string, Kind> = { web_search: webSearch, read_page: readPage }

export const kindOf = (s: Step): Kind => kinds[s.tool] ?? plain

/** What a step shows comes from its tool, and may be from an older Prometheus. */
export function field(s: Step, name: string): string | null {
  const v = (s.shown as Record<string, unknown> | null)?.[name]
  return typeof v === 'string' && v ? v : null
}
