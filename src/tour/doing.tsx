// Pictures for the tour of 1.17.0: what a model does in Prometheus itself, the list before it tidies up, an app it
// made and a zip it unpacked. They are the real cards, with sample words.

import { Changed } from '../agent/Changed'
import { FileChip } from '../chat/FileChip'
import { Did } from '../inside/Did'
import { RemoveCard } from '../inside/RemoveCard'
import { Played } from '../play/Apps'
import { SHOW } from '../play/steps'
import { text } from '../text'
import type { Changes, Message, Step } from '../types'

const t = text.tour.doing

export const step = (tool: string, shown: unknown, state: Step['state'] = 'done'): Step => ({ id: `tour-${tool}-${JSON.stringify(shown).length}`, round: 0, tool, state, shown, bodyAt: 0, thinkingAt: 0, totalMs: 0 })

export const answer = (more: Partial<Message>): Message => ({
  id: 'tour', chatId: 'tour', parentId: null, role: 'assistant', body: '', thinking: '', state: 'done', problem: null, model: null, modelName: null, place: null, thinkingMs: null, totalMs: null, usage: null,
  leftOut: 0, filesLeft: null, factsLeft: 0, memory: null, steps: [], changes: null, createdAt: 0, files: [], versions: [], copied: false, writtenBy: null, brings: [], ...more,
})

export const Asks = ({ words }: { words: string }) => <div className="question"><div className="bubble">{words}</div></div>

export const Doing = () => (
  <>
    <Asks words={t.asked} />
    <Did m={answer({ steps: [
      step('add_to_prometheus', { did: 'add', what: 'project', names: [t.project], back: {} }),
      step('change_in_prometheus', { did: 'change', what: 'setting', names: ['theme'], to: 'dark', back: {} }),
    ] })} />
  </>
)

export const Tidying = () => <RemoveCard step={step('remove_from_prometheus', { did: 'remove', what: 'conversation', how: 'archive', ask: { here: false, items: t.old.map((name) => ({ name, about: null })) } }, 'asking')} />

export const Playing = () => (
  <>
    <Asks words={t.make} />
    <Played m={answer({ steps: [step(SHOW, { name: t.game })] })} />
  </>
)

const unpacked: Changes = { state: 'done', cutShort: false, changes: t.files.map((path) => ({ kind: 'new', path })), leftOut: {} }

export const Unpacking = () => (
  <>
    <div className="question">
      <div className="chips"><FileChip file={{ id: 'tour', name: t.zip, kind: 'text', size: 0 }} /></div>
      <div className="bubble">{t.unpackIt}</div>
    </div>
    <Changed m={answer({})} changes={unpacked} busy={false} />
  </>
)
