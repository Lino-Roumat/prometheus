import { useState, type ReactNode } from 'react'
import { call } from '../host'
import { attempt } from '../store'
import { lookOfSending } from '../github/ask'
import { lookOfChanging, lookOfCreating, lookOfMerging } from '../github/keep'
import { field, value } from '../steps/field'
import { RemoveCard } from '../inside/RemoveCard'
import { ThreadsCard } from '../threads/ThreadsCard'
import { text } from '../text'
import type { Message, Step } from '../types'
import { Icon, type IconName } from '../ui/Icon'
import { Button } from '../ui/parts'
import { Diff } from './Diff'
import { useCalm } from './calm'
import './agent.css'

const t = text.agent.ask
const f = t.facts
const own = text.did.ask

/** What the core sends with a step that asks. */
export interface Asked {
  what: 'to_cloud' | 'automatic_updates' | 'memory_cloud' | 'readOutside' | 'changeOutside' | 'secret' | 'delete' | 'run' | 'pull_request' | 'comment' | 'merge' | 'create_repo' | 'change_repo'
  path?: string
  folder?: boolean
  undo?: boolean
  internet?: boolean
  deletes?: boolean
  /** A file with passwords a command names, or whether the file to delete is one. */
  secret?: string | boolean | null
  /** For a chat that would go on with a model that runs online. */
  model?: string
  service?: string
  /** For what goes to GitHub: see src/github/ask.tsx. */
  private?: boolean
  about?: string
  to?: { number: number; title: string } | null
  files?: object[]
  kept?: string[]
  /** For what happens there: see src/github/keep.tsx. */
  into?: string
  by?: string
  blocked?: boolean
  tests?: { all: number; waiting: number; failed: string[]; incomplete?: string[] }
  more?: number
  left?: number
  there?: boolean
  joins?: boolean
  stars?: number
  forks?: number
  ours?: boolean
  passwords?: { found: string[]; all: boolean } | null
}

export interface Look {
  icon: IconName
  title: string
  why?: string | null
  facts: [string, ReactNode][]
  /** What has no room beside a name. */
  below?: ReactNode
  yes?: string
  no?: string
}

function lookOf(s: Step, a: Asked, m: Message): Look {
  const path = a.path ?? ''
  const goesTo: [string, string] = [f.goesTo, t.goesTo(m.modelName ?? '', m.place === 'cloud')]
  switch (a.what) {
    case 'to_cloud': {
      const first = field(s, 'text')
      const why = (first ? own.toCloudNew : own.toCloudWhy)(a.model ?? '', a.service ?? '')
      return { icon: 'globe', title: own.toCloud, why, yes: own.toCloudYes, facts: [[own.model, a.model ?? ''], ...(first ? [[own.first, first] as [string, string]] : [])] }
    }
    case 'automatic_updates':
      return { icon: 'globe', title: own.autoTitle, why: own.autoWhy, yes: own.autoYes, no: own.autoNo, facts: [] }
    case 'memory_cloud':
      return { icon: 'globe', title: own.memoryCloud, why: own.memoryCloudWhy, yes: own.memoryCloudYes, no: own.memoryCloudNo, facts: [] }
    case 'readOutside':
      return { icon: 'file', title: t.outside, why: t.outsideWhy, facts: [[f.where, path], goesTo] }
    case 'secret':
      return { icon: 'file', title: t.secret, why: t.secretWhy, facts: [[f.file, path], goesTo] }
    case 'changeOutside':
      return { icon: 'pen', title: t.changeOutside, why: t.changeOutsideWhy, facts: [[f.file, path], [f.changes, <Diff text={field(s, 'diff') ?? ''} />], [f.undo, t.undoNo]] }
    case 'delete':
      return {
        icon: 'bin', title: t.deleteTitle(path, !!a.folder), why: field(s, 'why'), yes: t.delete, no: t.keep(!!a.folder),
        facts: [[a.folder ? f.folder : f.file, path], ...(a.secret ? [[f.passwords, t.withPasswords] as [string, string]] : []), [f.undo, a.undo ? t.undoFile(!!a.folder) : t.undoNotCopied]],
      }
    case 'pull_request':
    case 'comment':
      return lookOfSending(s, a)
    case 'merge':
      return lookOfMerging(s, a)
    case 'create_repo':
      return lookOfCreating(s, a)
    case 'change_repo':
      return lookOfChanging(s, a)
    case 'run': {
      const facts: Look['facts'] = [[f.command, <code>{field(s, 'command')}</code>]]
      if (a.internet) facts.push([f.internet, t.internetFact])
      if (a.deletes) facts.push([f.deletes, t.deletesFact])
      if (typeof a.secret === 'string') facts.push([f.passwords, t.passwordsFact(a.secret)])
      facts.push([f.undo, a.internet ? t.undoInternet : t.undoProject])
      const title = a.internet ? t.internet : a.deletes ? t.deletes : t.opensSecret
      return { icon: a.internet ? 'web' : a.deletes ? 'bin' : 'code', title, why: field(s, 'why'), facts }
    }
  }
}

export function AskCard({ step, m }: { step: Step; m: Message }) {
  const what = (value(step, 'ask') as { what?: string } | undefined)?.what
  if (what === 'remove') return <RemoveCard step={step} />
  return what === 'threads' ? <ThreadsCard step={step} m={m} /> : <StepCard step={step} m={m} />
}

/** One step of the coding agent, or something for GitHub. */
function StepCard({ step, m }: { step: Step; m: Message }) {
  const calm = useCalm()
  const [sent, setSent] = useState(false)
  const asked = value(step, 'ask') as Asked | undefined
  if (!asked) return null
  const look = lookOf(step, asked, m)
  const reply = async (yes: boolean) => {
    setSent(true)
    await attempt(call('reply', { id: step.id, yes }))
    setSent(false)
  }
  return (
    <section className="ask-card" aria-label={t.label}>
      <div>
        <h2><Icon name={look.icon} />{look.title}</h2>
        {look.why && <p className="muted">{look.why}</p>}
      </div>
      {look.facts.length > 0 && <dl>{look.facts.map(([name, what]) => <div key={name}><dt>{name}</dt><dd>{what}</dd></div>)}</dl>}
      {look.below}
      <div className="actions">
        <Button kind="main" disabled={!calm || sent} onClick={() => void reply(true)}>{look.yes ?? t.allow}</Button>
        <Button disabled={!calm || sent} onClick={() => void reply(false)}>{look.no ?? t.deny}</Button>
      </div>
    </section>
  )
}
