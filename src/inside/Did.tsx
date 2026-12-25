import { useState } from 'react'
import { call } from '../host'
import { onPhone } from '../phone/on'
import { field, value } from '../steps/field'
import { attempt, useApp } from '../store'
import { text } from '../text'
import type { Message, Step } from '../types'
import { Icon, type IconName } from '../ui/Icon'
import { Button } from '../ui/parts'
import { restart, useLeaving } from '../updates/restart'
import { goOf, goThere } from './go'
import { doneIn, insideKinds, namesOf } from './steps'
import './inside.css'

const t = text.did

function iconOf(s: Step): IconName {
  const how = field(s, 'how')
  if (how) return how === 'delete' ? 'bin' : 'box'
  return ({ conversation: 'speech', project: 'projects', creation: 'creations', file: 'file', memory: 'save', update: 'save' } as Record<string, IconName>)[field(s, 'what') ?? ''] ?? 'gear'
}

/** For the version this step got, as long as it waits. */
function Restart({ version }: { version?: string }) {
  const update = useApp((s) => s.update)
  const leaving = useLeaving()
  if ((update.state !== 'ready' && update.state !== 'leaving') || update.version !== version) return null
  return <Button kind="main" disabled={leaving} onClick={() => void restart()}>{leaving ? text.updates.restarting : onPhone ? text.phone.updates.now : text.updates.restart}</Button>
}

function Line({ s, chat }: { s: Step; chat: string }) {
  const [sent, setSent] = useState(false)
  const chats = useApp((x) => x.chats)
  const projects = useApp((x) => x.projects)
  const undone = value(s, 'undone') === true
  const go = goOf(s, { chats, projects }, chat)
  const names = namesOf(s)
  const what = field(s, 'what')
  const undo = async () => {
    setSent(true)
    await attempt(call('undo_step', { id: s.id }))
    setSent(false)
  }
  return (
    <div data-undone={undone}>
      <Icon name={s.state === 'failed' ? 'pc' : iconOf(s)} />
      <div><b>{s.state === 'failed' ? t.yours : doneIn(s)}</b>{undone ? <span className="muted">{t.undone}</span> : what !== 'setting' && what !== 'update' && names.length > 0 && <span className="muted">{names.join(', ')}</span>}</div>
      {go && !undone && <Button onClick={() => goThere(go)}>{s.state === 'failed' ? t.openSettings : t.open}</Button>}
      {what === 'update' && <Restart version={names[0]} />}
      {!!value(s, 'back') && <Button disabled={sent} onClick={() => void undo()}>{t.undo}</Button>}
    </div>
  )
}

/** What an answer did in Prometheus itself, with the way there and the way back. */
export function Did({ m }: { m: Message }) {
  const did = m.steps.filter((s) => s.tool in insideKinds && field(s, 'did') !== 'look' && !value(s, 'same') && (s.state === 'done' || (s.state === 'failed' && value(s, 'go'))))
  // several things only the person can do are one place in Settings
  const once = did.filter((s, n) => s.state === 'done' || did.findIndex((x) => x.state === 'failed') === n)
  if (!once.length) return null
  return <section className="sent did" aria-label={t.label}>{once.map((s) => <Line key={s.id} s={s} chat={m.chatId} />)}</section>
}
