import { useEffect, useState } from 'react'
import { send } from '../chat/send'
import { chosenModel } from '../chosen'
import { call, shell } from '../host'
import { onPhone } from '../phone/on'
import { field, value } from '../steps/field'
import { attempt, get, openChat, useApp } from '../store'
import { text } from '../text'
import type { Message, Project, Step } from '../types'
import { Icon } from '../ui/Icon'
import { Button, OnPc } from '../ui/parts'
import { appsIn, nameOf } from './steps'
import './play.css'

const t = text.play

/** One app the agent made, and what became of it when it was opened. */
function App({ s, chat }: { s: Step; chat: string }) {
  const state = useApp((x) => x.apps[s.id])
  const busy = useApp((x) => x.busy.includes(chat))
  const [asked, setAsked] = useState(false)
  const name = nameOf(s)
  const now = state?.now ?? 'closed'
  const close = () => attempt(call('close_app', { id: s.id }))
  const repair = async () => {
    setAsked(true)
    await openChat(chat)
    const model = chosenModel(get())
    if (model && (await attempt(send({ chatId: chat, model, text: t.repairAsk(name, state?.trouble ?? '') })))) await close()
    setAsked(false)
  }
  const words = now === 'starting' ? t.starting : now === 'open' ? t.open : t.how(value(s, 'typed') === true, value(s, 'internet') === true)
  return (
    <div>
      <Icon name="play" filled />
      <div>
        <b>{name}</b>
        <span className="muted" role="status">{words}</span>
        {typeof state?.trouble === 'string' && (
          <div className="trouble" role="alert">
            <span>{t.trouble}</span>
            {state.trouble && <pre className="output">{state.trouble}</pre>}
            <Button disabled={busy || asked} onClick={() => void repair()}>{t.repair}</Button>
          </div>
        )}
      </div>
      {now !== 'closed' ? <Button aria-label={t.closeIt(name)} onClick={() => void close()}>{t.close}</Button>
        : onPhone ? <OnPc>{t.onPc}</OnPc>
        : <Button kind="main" aria-label={t.playIt(name)} title={field(s, 'command') ?? undefined} onClick={() => void attempt(shell('play', { id: s.id }))}>{t.play}</Button>}
    </div>
  )
}

/** What an answer made that can be opened. */
export function Played({ m }: { m: Message }) {
  const all = appsIn(m.steps)
  if (!all.length) return null
  return <section className="sent apps" aria-label={t.label}>{all.map((s) => <App key={s.id} s={s} chat={m.chatId} />)}</section>
}

/** Everything in a project that can be opened. */
export function Apps({ project: p }: { project: Project }) {
  const [all, setAll] = useState<{ chatId: string; step: Step }[]>([])
  const busy = useApp((s) => s.busy.length)
  useEffect(() => {
    let here = true
    void attempt(call<typeof all>('apps', { id: p.id })).then((a) => here && a && setAll(a))
    return () => {
      here = false
    }
    // an answer that just ended may have made one
  }, [p.id, p.folder, busy])
  if (!all.length || !p.folder) return null
  return (
    <section className="project-apps" aria-label={t.title}>
      <div className="aside-title"><h2>{t.title}</h2></div>
      <div className="sent apps">{all.map(({ chatId, step }) => <App key={step.id} s={step} chat={chatId} />)}</div>
    </section>
  )
}
