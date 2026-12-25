// How the steps on GitHub look.

import { beforeChange, field, value, type Kind } from '../steps/field'
import { explain, text } from '../text'
import type { Problem, Step } from '../types'

const t = text.github.steps
const number = (s: Step, name: string) => Number(value(s, name) ?? 0)
const pull = (s: Step) => value(s, 'pull') === true
const copying = (s: Step, or: string) => beforeChange(s) ?? or

/** What went wrong, or what the person said instead, before what the step itself has to say. */
const more = (inside: (s: Step) => string | null) => (s: Step) => {
  const problem = value(s, 'problem') as Problem | undefined
  if (problem) return explain({ ...problem, app: problem.app ?? text.github.name }).text
  const words = field(s, 'words')
  if (s.state === 'refused') return words && text.agent.steps.youSaid(words)
  return s.state === 'done' ? inside(s) : null
}

function line(done: (s: Step) => string) {
  return (s: Step) => {
    const said = (s.state === 'failed' ? t.failed : s.state === 'refused' ? t.no : {}) as Record<string, string>
    const code = (value(s, 'problem') as Problem | undefined)?.code
    if (code === 'github_pushed' || code === 'github_half') return t.pushed
    if (code === 'github_made') return t.created(field(s, 'repo') ?? '')
    return said[s.tool] ?? done(s)
  }
}

type Listed = keyof typeof t.listed
const kind = (s: Step) => (field(s, 'kind') ?? 'issues') as Listed
type Changed = keyof typeof t.changed
type Part = 'talk' | 'changes' | 'checks'
const part = (s: Step) => (field(s, 'part') ?? 'talk') as Part

export const githubKinds: Record<string, Kind> = {
  list_github: {
    mood: 'think',
    now: (s) => t.listing[kind(s)],
    line: line((s) => t.listed[kind(s)] + t.withWords(s.state === 'done' ? field(s, 'words') : null)),
    more: more((s) => value(s, 'partial') ? t.partial(number(s, 'count')) : t.found(number(s, 'count'))),
  },
  read_github: {
    mood: 'think',
    now: (s) => (value(s, 'number') ? t.reading[part(s)](number(s, 'number')) : t.reading.main),
    line: line((s) => {
      const n = number(s, 'number')
      if (!n) return t.read.main
      return part(s) === 'talk' ? t.read.talk(n, pull(s)) : t.read[part(s) as 'changes' | 'checks'](n)
    }),
    together: (all) => t.readAll(all.length),
    more: more((s) => [field(s, 'title'), part(s) === 'checks' && t.tests(number(s, 'count'), number(s, 'failed'), number(s, 'waiting'), number(s, 'incomplete'))].filter(Boolean).join(': ') || null),
  },
  get_latest: {
    mood: 'run',
    now: (s) => copying(s, t.getting),
    line: line((s) => (value(s, 'number') ? t.got.pull(number(s, 'number')) : t.got.main)),
    more: more((s) => t.files(number(s, 'files'))),
  },
  open_pull_request: {
    mood: 'run',
    now: (s) => copying(s, t.preparing),
    line: line((s) => (value(s, 'adds') ? t.added : t.opened)(number(s, 'number'))),
    more: more((s) => field(s, 'title')),
  },
  comment_on_github: {
    mood: 'speak',
    now: () => t.commenting,
    line: line((s) => (value(s, 'new') === true ? t.issue(number(s, 'number')) : t.commented(pull(s), number(s, 'number')))),
    more: more((s) => field(s, 'title')),
  },
  merge_pull_request: {
    mood: 'run',
    now: () => t.lookingMerge,
    line: line((s) => t.merged(number(s, 'number'))),
    more: more((s) => field(s, 'title')),
  },
  list_repositories: {
    mood: 'think',
    now: () => t.lookingRepos,
    line: line(() => t.lookedRepos),
    more: more((s) => t.found(number(s, 'count'))),
  },
  create_repository: {
    mood: 'run',
    now: (s) => copying(s, t.creating),
    line: line((s) => t.created(field(s, 'repo') ?? '')),
    more: more((s) => field(s, 'title')),
  },
  change_repository: {
    mood: 'run',
    now: () => t.changing,
    line: line((s) => t.changed[(field(s, 'change') ?? 'archive') as Changed](field(s, 'repo') ?? '')),
    more: more(() => null),
  },
}
