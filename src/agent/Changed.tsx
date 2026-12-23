import { useEffect, useState } from 'react'
import { call, shell } from '../host'
import { attempt, refreshOpen } from '../store'
import { text } from '../text'
import type { Changes, Message } from '../types'
import { Icon } from '../ui/Icon'
import { Button, Dialog } from '../ui/parts'
import { Diff } from './Diff'
import './agent.css'

const t = text.agent.changes
/** More than this and the answer above would be pushed away. */
const FEW = 8
/** The same as in core/src/agent/open.rs. */
const LOOKED_AT = /\.(html?|png|jpe?g|gif|webp|svg|pdf|txt|md|csv|mp4)$/i

type One = Changes['changes'][number]
interface Seen {
  diff?: string
  added?: number
  removed?: number
  secret?: boolean
}

/** The lines one answer changed in a file. */
export function Lines({ messageId, path }: { messageId: string; path: string }) {
  const [seen, setSeen] = useState<Seen | null>(null)
  useEffect(() => {
    let here = true
    void attempt(call<Seen>('see_change', { id: messageId, path })).then((s) => here && setSeen(s))
    return () => {
      here = false
    }
  }, [messageId, path])
  if (!seen) return null
  return seen.diff ? <Diff text={seen.diff} /> : <p className="muted">{seen.secret ? t.secret : t.noWords}</p>
}

/** Opens a file in the program Windows has for it, when it is one to look at. */
export function OpenFile({ messageId, path }: { messageId: string; path: string }) {
  if (!LOOKED_AT.test(path)) return null
  return <button type="button" className="quiet" aria-label={t.openIt(path)} onClick={() => void attempt(shell('open_file', { id: messageId, path }))}>{t.open}</button>
}

function Row({ m, one, there }: { m: Message; one: One; there: boolean }) {
  const [open, setOpen] = useState(false)
  const git = one.path === '.git' || one.path.endsWith('/.git')
  const inside = <><small>{t.kinds[one.kind]}</small><span>{git ? t.git : one.path}</span></>
  if (git) return <li><div className="changed-file">{inside}</div></li>
  return (
    <li>
      <div>
        <button type="button" className="changed-file" aria-expanded={open} onClick={() => setOpen(!open)}>
          {inside}
          <Icon name={open ? 'down' : 'right'} size={16} />
        </button>
        {there && one.kind !== 'deleted' && <OpenFile messageId={m.id} path={one.path} />}
      </div>
      {open && <Lines messageId={m.id} path={one.path} />}
    </li>
  )
}

type Done = { is: 'asks'; edited: string[] } | { is: 'done'; kept: string[]; failed: string[] }

/** What an answer changed in the project, whoever did it, and the way back. */
export function Changed({ m, changes: c, busy }: { m: Message; changes: Changes; busy: boolean }) {
  const [all, setAll] = useState(false)
  const [working, setWorking] = useState(false)
  const [edited, setEdited] = useState<string[] | null>(null)
  const [last, setLast] = useState<{ kept: string[]; failed: string[] } | null>(null)
  const undone = c.state === 'undone' || c.state === 'bringingBack'

  const go = async (how: 'ask' | 'keep' | 'replace') => {
    setEdited(null)
    setWorking(true)
    const done = await attempt(call<Done>('undo_changes', { id: m.id, back: undone, edited: how }))
    if (done?.is === 'asks') setEdited(done.edited)
    if (done?.is === 'done') {
      setLast(done)
      await refreshOpen(m.chatId)
    }
    setWorking(false)
  }

  const failed = last?.failed.length ? <p className="note">{t.failed(last.failed)}</p> : null
  const question = edited && (
    <Dialog title={t.editedTitle} onClose={() => setEdited(null)}>
      <h2>{t.editedTitle}</h2>
      <p className="muted">{undone ? t.editedBack : t.editedAbout}</p>
      <ul className="edited">{edited.map((p) => <li key={p}>{p}</li>)}</ul>
      <div className="actions">
        <Button onClick={() => setEdited(null)}>{text.cancel}</Button>
        <Button kind="danger" onClick={() => void go('replace')}>{undone ? t.replaceBack : t.replace}</Button>
        <Button kind="main" autoFocus onClick={() => void go('keep')}>{undone ? t.keepMineBack : t.keepMine}</Button>
      </div>
    </Dialog>
  )

  if (undone) {
    const words = c.state === 'bringingBack' ? t.halfBack : last?.kept.length ? t.kept(last.kept) : t.undone
    return (
      <>
        <section className="changed undone" role="status">
          <span>{words}</span>
          <Button disabled={busy || working} onClick={() => void go('ask')}>{working ? t.bringing : c.state === 'bringingBack' ? t.again : t.bring}</Button>
        </section>
        {failed}
        {question}
      </>
    )
  }
  const shown = all || c.changes.length <= FEW + 1 ? c.changes : c.changes.slice(0, FEW)
  return (
    <>
      <section className="changed" aria-label={t.title}>
        <header>
          <h2>{t.title}</h2>
          <Button disabled={busy || working} onClick={() => void go('ask')}>{working ? t.undoing : c.state === 'undoing' ? t.again : t.undo}</Button>
        </header>
        {c.state === 'undoing' && <p className="muted">{t.halfUndone}</p>}
        <ul>{shown.map((one) => <Row key={one.path} m={m} one={one} there={c.state === 'done'} />)}</ul>
        {shown.length < c.changes.length && <button type="button" className="quiet" onClick={() => setAll(true)}>{t.all(c.changes.length)}</button>}
      </section>
      {failed}
      {c.cutShort && <p className="note">{t.cutShort}</p>}
      {t.leftOut(c.leftOut).map((l) => <p key={l} className="note">{l}</p>)}
      {question}
    </>
  )
}
