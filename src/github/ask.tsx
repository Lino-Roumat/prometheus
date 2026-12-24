import { useState } from 'react'
import type { Asked, Look } from '../agent/AskCard'
import { Diff } from '../agent/Diff'
import { field, value } from '../steps/field'
import { text } from '../text'
import type { Step } from '../types'
import { Icon } from '../ui/Icon'
import './github.css'

const t = text.github.ask
const f = t.facts
/** More than this and the buttons would be far away. */
const FEW = 6

/** One file of a pull request, as core/src/github/bundle.rs sends it. */
export interface One {
  kind: 'new' | 'changed' | 'deleted' | 'moved'
  path: string
  added: number
  removed: number
  diff?: string
  secret: boolean
  /** Too long to be shown with all the others. */
  big?: boolean
}

function File({ one }: { one: One }) {
  const [open, setOpen] = useState(false)
  return (
    <li>
      <button type="button" className="changed-file" aria-expanded={open} onClick={() => setOpen(!open)}>
        <small>{t.kinds[one.kind]}</small>
        <span>{one.path}</span>
        {one.diff == null ? <small className="amount">{t.binary}</small> : <small className="amount"><ins>+{one.added}</ins> <del>−{one.removed}</del></small>}
        <Icon name={open ? 'down' : 'right'} size={16} />
      </button>
      {open && (one.diff ? <Diff text={one.diff} /> : <p className="muted">{one.secret ? t.noDiffSecret : one.big ? t.noDiffBig : one.diff === '' ? t.unchanged : t.noDiff}</p>)}
    </li>
  )
}

/** `more` when there are files that the core did not list. */
export function Files({ files, more = 0 }: { files: One[]; more?: number }) {
  const [all, setAll] = useState(false)
  const shown = all || files.length <= FEW + 1 ? files : files.slice(0, FEW)
  return (
    <div className="going">
      <ul>{shown.map((one) => <File key={one.path} one={one} />)}</ul>
      {shown.length < files.length && <button type="button" className="quiet" onClick={() => setAll(true)}>{t.all(files.length)}</button>}
      {more > 0 && <p className="muted">{t.more(more)}</p>}
    </div>
  )
}

/** As it will be sent, letter for letter, so nothing can hide in it. */
export const Words = ({ text }: { text: string }) => <div className="sent-words">{text}</div>

export function passwords(files: One[]): Look['facts'] {
  const secret = files.filter((one) => one.secret)
  const [gone, there] = [secret.filter((one) => one.kind === 'deleted'), secret.filter((one) => one.kind !== 'deleted')]
  return [
    ...(there.length ? [[f.passwords, t.passwords(there.map((one) => one.path))] as [string, string]] : []),
    ...(gone.length ? [[f.passwords, t.passwordsGone(gone.map((one) => one.path))] as [string, string]] : []),
  ]
}

/** The question before something is sent to GitHub. */
export function lookOfSending(s: Step, a: Asked): Look {
  const [title, n, about] = [field(s, 'title') ?? '', value(s, 'number') as number, a.about ?? '']
  const to: [string, string] = [f.to, t.to(field(s, 'repo') ?? '', a.private !== false)]
  if (a.what === 'comment') {
    const isNew = value(s, 'new') === true
    const pull = value(s, 'pull') === true
    return {
      icon: 'speech', title: isNew ? t.issue : t.comment(pull, n), why: t.sayWhy, yes: t.send, no: t.no,
      facts: [to, [isNew ? f.title : f.on, title], [f.text, <Words text={about} />], [f.undo, t.undoSay]],
    }
  }
  const files = (a.files ?? []) as One[]
  const facts: Look['facts'] = [to]
  if (a.to) facts.push([f.on, `#${a.to.number} ${a.to.title}`])
  facts.push([f.title, title])
  if (about) facts.push([f.about, <Words text={about} />])
  facts.push(...passwords(files))
  if (a.kept?.length) facts.push([f.kept, t.kept(a.kept)])
  facts.push([f.undo, t.undoSend])
  return { icon: 'pull', title: a.to ? t.add(a.to.number) : t.open, why: t.sendWhy, facts, yes: t.send, no: t.no, below: <Files files={files} /> }
}
