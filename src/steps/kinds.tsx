// How the steps of each tool look. A tool without an entry here is shown by the `title` and `detail`
// it gives.

import { agentKinds } from '../agent/steps'
import { cardKinds } from '../cards/steps'
import { fileKinds } from '../files/steps'
import { githubKinds } from '../github/steps'
import { insideKinds } from '../inside/steps'
import { playKinds } from '../play/steps'
import { text } from '../text'
import { threadKinds } from '../threads/steps'
import type { Step } from '../types'
import { maxKinds } from './max'
import { readPage, webSearch } from '../web/kinds'
import { field, type Kind } from './field'

const t = text.steps

const plain: Kind = {
  mood: 'run',
  now: (s) => field(s, 'title') ?? t.working,
  line: (s) => field(s, 'title') ?? (s.state === 'failed' ? t.failed : t.worked),
  more: (s) => field(s, 'detail'),
}

/** By the name of the tool. */
const kinds: Record<string, Kind> = { ...agentKinds, ...githubKinds, ...threadKinds, ...insideKinds, ...playKinds, ...cardKinds, ...fileKinds, ...maxKinds, web_search: webSearch, read_page: readPage }

export const kindOf = (s: Step): Kind => kinds[s.tool] ?? plain
