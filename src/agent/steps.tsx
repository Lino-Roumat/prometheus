// How the steps of the coding agent look.

import type { ReactNode } from 'react'
import { beforeChange, field, value, type Kind } from '../steps/field'
import { text } from '../text'
import type { Step } from '../types'
import { Diff } from './Diff'

const t = text.agent.steps

const path = (s: Step) => field(s, 'path') ?? ''
const paths = (all: Step[]) => [...new Set(all.map(path))]
const number = (s: Step, name: string) => Number(value(s, name) ?? 0)

/** The line of a step that did not come to a good end is the same for every tool. */
function line(done: (s: Step) => string): (s: Step) => string {
  return (s) => {
    const bad = s.state === 'refused' ? t.no : s.state === 'failed' ? t.failed : null
    if (!bad) return done(s)
    const say = (bad as Record<string, string | ((p: string) => string)>)[s.tool]
    if (typeof say === 'function') return path(s) ? say(path(s)) : text.steps.failed
    return say ?? (s.state === 'refused' ? t.no.other : done(s))
  }
}

function Words({ s, children }: { s: Step; children?: ReactNode }) {
  const said = field(s, 'words')
  const known = path(s).includes('/') ? path(s) : null
  if (!said && !known && !children) return null
  return <>{known && <div>{known}</div>}{said && <div>{t.youSaid(said)}</div>}{children}</>
}

/** Null when there is nothing under the line, so it can't be opened. */
const more = (inside: (s: Step) => ReactNode) => (s: Step) => {
  const shown = inside(s)
  return shown || field(s, 'words') || path(s).includes('/') ? <Words s={s}>{shown}</Words> : null
}

const files = (now: (p: string) => string, done: (s: Step) => string, together: (p: string[]) => string): Kind => ({
  mood: 'code',
  now: (s) => beforeChange(s) ?? now(path(s)),
  line: line(done),
  together: (all) => together(paths(all)),
  more: more((s) => field(s, 'diff') && <Diff text={field(s, 'diff')!} />),
})

const wrote = (s: Step) => (field(s, 'kind') === 'same' ? t.same : field(s, 'kind') === 'changed' ? t.changed : t.made)(path(s))

function Program({ s }: { s: Step }) {
  const [command, output] = [field(s, 'command'), field(s, 'output')]
  return (
    <>
      {command && <pre className="command">{command}</pre>}
      {output ? <pre className="output">{output}</pre> : s.state !== 'running' && s.state !== 'refused' && <div>{t.noOutput}</div>}
      {field(s, 'words') && <div>{t.youSaid(field(s, 'words')!)}</div>}
    </>
  )
}

/** Models are asked to say what a command is for. It is shown as they wrote it. */
const why = (s: Step, or: string) => {
  const w = field(s, 'why')?.replace(/\.$/, '')
  return w ? w[0]!.toUpperCase() + w.slice(1) : or
}
const code = (s: Step) => value(s, 'code')

export const agentKinds: Record<string, Kind> = {
  list_files: {
    mood: 'think',
    now: () => t.looking,
    line: line((s) => (field(s, 'pattern') ? t.lookedFor(field(s, 'pattern')!) : t.looked)),
    together: () => t.looked,
    more: more((s) => value(s, 'count') !== undefined && t.foundFiles(number(s, 'count'))),
  },
  read_file: {
    mood: 'think',
    now: (s) => t.reading(path(s)),
    line: line((s) => t.read(path(s))),
    together: (all) => t.readAll(paths(all)),
    more: more((s) => number(s, 'of') > 0 && t.readPart(number(s, 'from'), number(s, 'to'), number(s, 'of'))),
  },
  find_text: {
    mood: 'think',
    now: (s) => t.finding(field(s, 'text') ?? ''),
    line: line((s) => t.found(field(s, 'text') ?? '')),
    together: (all) => t.foundTimes(all.length),
    more: more((s) => {
      const [from, to, count] = ['from', 'to', 'count'].map((key) => number(s, key)) as [number, number, number]
      if (from && (from > 1 || to < count)) return t.matches(from, to, count)
      return value(s, 'count') !== undefined && t.places(count, number(s, 'files'))
    }),
  },
  edit_file: files(t.changing, (s) => t.changed(path(s)), t.changedAll),
  write_file: { ...files(t.writing, wrote, t.madeAll), together: (all) => (all.every((s) => field(s, 'kind') === 'new') ? t.madeAll : t.changedAll)(paths(all)) },
  delete: { ...files(t.deleting, (s) => t.deleted(path(s)), t.deletedAll), mood: 'run' },
  unpack_zip: {
    mood: 'run',
    now: (s) => beforeChange(s) ?? t.unpacking(field(s, 'zip') ?? ''),
    line: (s) => (s.state === 'done' ? t.unpacked : t.notUnpacked)(field(s, 'zip') ?? ''),
    more: (s) => (value(s, 'count') === undefined ? null : `${t.foundFiles(number(s, 'count'))}${field(s, 'folder') ? `, ${field(s, 'folder')}` : ''}`),
  },
  run: {
    mood: 'run',
    now: (s) => beforeChange(s) ?? why(s, t.running),
    line: (s) => {
      const words = why(s, t.ran)
      if (s.state === 'refused') return t.no.run
      if (s.state === 'failed') return t.ended(words)
      return s.state === 'done' && code(s) === null ? t.goesOn(words) : words
    },
    more: (s) => <Program s={s} />,
  },
  check_program: { mood: 'run', now: () => t.checking, line: () => t.checked, together: (all) => t.checkedTimes(all.length), more: (s) => <Program s={s} /> },
  stop_program: { mood: 'run', now: () => t.stopping, line: () => t.stopped, more: (s) => <Program s={s} /> },
}
