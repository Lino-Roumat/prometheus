// Pictures for the tour of 1.21.0: Max among the efforts, and what it does. They are the real lists, with sample steps.

import { Levels as List } from '../chat/EffortMenu'
import { runs } from '../steps/max'
import { kindOf } from '../steps/kinds'
import { Steps } from '../steps/Steps'
import { text } from '../text'
import type { Message, Step } from '../types'
import { Nano } from '../ui/Nano'

const HALF_AN_HOUR = 31 * 60_000

export const Levels = () => <div className="tour-window effort-menu"><List all={['off', 'low', 'medium', 'high', 'max']} chosen="max" onPick={() => {}} /></div>

/** An answer that is being written, or was. */
function Working({ shown }: { shown: [Step['state'], object][] }) {
  const steps = shown.map(([state, shown], n) => ({ id: String(n), round: n, tool: 'max', state, shown, bodyAt: 0, thinkingAt: 0, totalMs: null }) as Step)
  const m = { body: '', thinking: '', steps } as unknown as Message
  const now = runs(m)
  return (
    <div className="answer">
      <div className="status"><Nano mood={now ? 'think' : 'idle'} size={52} /><span data-live={!!now}>{now ? kindOf(now).now(now) : text.chat.worked(HALF_AN_HOUR)}</span></div>
      <Steps m={m} live={false} thinking={false} />
      {now && <p className="note">{text.max.hint}</p>}
    </div>
  )
}

export const Tried = () => <Working shown={[
  ['done', { what: 'try', n: 8, of: 8 }],
  ['done', { what: 'open', of: 8, broken: 3 }],
  ['done', { what: 'compare' }],
  ['done', { what: 'improve' }],
  ['done', { what: 'check', n: 1 }],
]} />

export const Busy = () => <Working shown={[['done', { what: 'try', n: 1, of: 8 }], ['done', { what: 'try', n: 2, of: 8 }], ['running', { what: 'try', n: 3, of: 8 }]]} />
