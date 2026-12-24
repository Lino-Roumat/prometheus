import { field, value, type Kind } from '../steps/field'
import { text } from '../text'
import { givenIn } from './ThreadsCard'

const t = text.threads.steps

/** How sharing out work and reading another thread look, by the name of the tool. */
export const threadKinds: Record<string, Kind> = {
  start_threads: {
    mood: 'think',
    now: () => t.giving,
    line: (s) => (s.state === 'done' ? t.gave(givenIn(s).length) : s.state === 'failed' ? t.couldNot : t.refused),
    more: (s) => (value(s, 'words') ? text.agent.steps.youSaid(field(s, 'words') ?? '') : null),
  },
  read_thread: {
    mood: 'search',
    now: (s) => t.reading(field(s, 'name') ?? ''),
    line: (s) => (s.state === 'failed' ? t.notRead : t.read)(field(s, 'name') ?? ''),
  },
}
