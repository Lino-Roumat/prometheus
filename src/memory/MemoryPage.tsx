import { useState, type ReactNode } from 'react'
import { call } from '../host'
import { onPhone } from '../phone/on'
import { Picture } from '../projects/Picture'
import { byName, projectOf } from '../projects/state'
import { attempt, goTo, useApp } from '../store'
import { text } from '../text'
import type { Memory } from '../types'
import { Icon } from '../ui/Icon'
import { Mark } from '../ui/Nano'
import { Button, FindBox, IconButton, Popover } from '../ui/parts'
import { useMemories } from './state'

const t = text.memory
type Kind = Memory['kind']
type Place = Pick<Memory, 'kind' | 'projectId'>
const KINDS: Kind[] = ['you', 'answers', 'project']

/** Chooses whether a fact counts everywhere or in one project. */
function Where({ at, onPick }: { at: Place; onPick: (p: Place) => void }) {
  const projects = useApp((s) => s.projects)
  const name = at.kind === 'project' ? projects.find((p) => p.id === at.projectId)?.name : t.groups[at.kind][0]
  return (
    <Popover title={t.where} className="where-menu below" button={(p) => <Button aria-label={`${t.where}: ${name}`} {...p}>{name}<Icon name="down" size={16} /></Button>}>
      {(close) => {
        const row = (to: Place, name: string, lead?: ReactNode) => (
          <button key={to.projectId ?? to.kind} type="button" className="item" onClick={() => { close(); onPick(to) }}>
            {lead}<span className="name">{name}</span>{to.kind === at.kind && to.projectId === at.projectId && <Icon name="check" />}
          </button>
        )
        return (
          <>
            {row({ kind: 'you', projectId: null }, t.groups.you[0]!)}
            {row({ kind: 'answers', projectId: null }, t.groups.answers[0]!)}
            {projects.length > 0 && <h3>{t.groups.project[0]}</h3>}
            {[...projects].sort(byName).map((p) => row({ kind: 'project', projectId: p.id }, p.name, <Picture icon={p.icon} colour={p.colour} />))}
          </>
        )
      }}
    </Popover>
  )
}

function Editor({ old, onDone }: { old?: Memory; onDone: (saved: boolean) => void }) {
  const [words, setWords] = useState(old?.text ?? '')
  const [at, setAt] = useState<Place>({ kind: old?.kind ?? 'you', projectId: old?.projectId ?? null })
  const save = async () => {
    if (!words.trim()) return
    if (await attempt(call<Memory>('write_fact', { id: old?.id ?? null, text: words, ...at }))) onDone(true)
  }
  return (
    <div className="fact-edit">
      <textarea
        rows={2} autoFocus maxLength={500} aria-label={t.words} placeholder={t.hint} value={words} onChange={(e) => setWords(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Escape') onDone(false)
          if (onPhone || e.key !== 'Enter' || e.shiftKey || e.nativeEvent.isComposing) return
          e.preventDefault()
          void save()
        }}
      />
      <div>
        <Button kind="main" disabled={!words.trim()} onClick={() => void save()}>{text.save}</Button>
        <Button onClick={() => onDone(false)}>{text.cancel}</Button>
        <span className="space" />
        <Where at={at} onPick={setAt} />
      </div>
    </div>
  )
}

function Fact({ m, onEdit, onDelete }: { m: Memory; onEdit: () => void; onDelete: () => void }) {
  const chat = useApp((s) => s.chats.find((c) => c.id === m.chatId)?.title ?? null)
  const project = useApp((s) => projectOf(s, m.projectId))
  return (
    <li>
      {project && <span title={project.name}><Picture icon={project.icon} colour={project.colour} /></span>}
      <div>
        <p>{m.text}</p>
        <small className="muted">{m.byPerson ? t.byYou(m.learnedAt) : t.from(chat, m.learnedAt)}</small>
      </div>
      <IconButton icon="pen" label={t.edit} onClick={onEdit} />
      <IconButton icon="bin" label={t.remove} onClick={onDelete} />
    </li>
  )
}

/** Who can read it, always in sight. */
function Readers() {
  const { memory = true, memoryCloud = false } = useApp((s) => s.settings)
  return (
    <p className="muted readers">
      <Mark place="local" off={!memory} />
      {memory && memoryCloud && <Mark place="cloud" />}
      <span>{!memory ? t.paused : memoryCloud ? t.everyone : t.localOnly} <button type="button" onClick={() => goTo('settings')}>{t.change}</button></span>
    </p>
  )
}

export function MemoryPage() {
  const [all, read] = useMemories()
  const projects = useApp((s) => s.projects)
  const [find, setFind] = useState('')
  /** The fact being changed, or 'new'. */
  const [editing, setEditing] = useState<string | null>(null)
  const [asking, setAsking] = useState(false)
  const [gone, setGone] = useState(false)
  if (!all) return null

  const done = (saved: boolean) => {
    setEditing(null)
    if (saved) void read()
  }
  const remove = async (id: string | null) => {
    setAsking(false)
    if ((await attempt(call('delete_facts', { id }).then(() => true))) === null) return
    setGone(true)
    await read()
  }
  const putBack = async () => {
    setGone(false)
    await attempt(call('undo_delete'))
    await read()
  }
  const wanted = find.trim().toLowerCase()
  const nameOf = (m: Memory) => projects.find((p) => p.id === m.projectId)?.name ?? ''
  const found = all.filter((m) => m.id === editing || `${m.text} ${nameOf(m)}`.toLowerCase().includes(wanted))
  const groups = KINDS.map((kind) => {
    const list = found.filter((m) => m.kind === kind)
    if (kind === 'project') list.sort((a, b) => nameOf(a).localeCompare(nameOf(b)))
    return { kind, list }
  }).filter((g) => g.list.length > 0 || (g.kind === 'you' && editing === 'new'))

  return (
    <div className="settings memory">
      <header>
        <div><h1>{t.title}</h1><Readers /></div>
        <FindBox label={t.find} value={find} onChange={setFind} />
        <Button kind="main" onClick={() => { setFind(''); setGone(false); setEditing('new') }}><Icon name="plus" />{t.add}</Button>
      </header>
      {groups.map(({ kind, list }) => (
        <section key={kind} aria-label={t.groups[kind][0]}>
          <div className="section-title"><h2>{t.groups[kind][0]}</h2><p className="muted">{t.groups[kind][1]}</p></div>
          <ul className="facts">
            {kind === 'you' && editing === 'new' && <li><Editor onDone={done} /></li>}
            {list.map((m) => editing === m.id
              ? <li key={m.id}><Editor old={m} onDone={done} /></li>
              : <Fact key={m.id} m={m} onEdit={() => { setGone(false); setEditing(m.id) }} onDelete={() => void remove(m.id)} />)}
          </ul>
        </section>
      ))}
      {!groups.length && <p className="nothing muted">{all.length ? t.none : t.empty}</p>}
      {all.length > 0 && (
        <footer>
          {asking
            ? <><span>{t.removeAllAsk}</span><Button kind="main" onClick={() => void remove(null)}>{t.removeAllYes}</Button><Button onClick={() => setAsking(false)}>{text.cancel}</Button></>
            : <Button kind="danger" onClick={() => setAsking(true)}>{t.removeAll}</Button>}
        </footer>
      )}
      {gone && <div className="gone" role="status"><span>{t.removed}</span><button type="button" onClick={() => void putBack()}>{t.undo}</button></div>}
    </div>
  )
}
