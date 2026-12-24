import { useState } from 'react'
import { useCalm } from '../agent/calm'
import { call } from '../host'
import { attempt } from '../store'
import { value } from '../steps/field'
import { text } from '../text'
import type { Message, Step } from '../types'
import { Icon } from '../ui/Icon'
import { Button } from '../ui/parts'
import './threads.css'

const t = text.threads.ask

export interface GivenThread {
  name: string
  job: string
  /** The thread that does it. */
  chat: string | null
}

export const givenIn = (s: Step): GivenThread[] => (value(s, 'threads') as GivenThread[] | undefined) ?? []

/** The threads the main chat would like to start. Nothing starts before the person says so. */
export function ThreadsCard({ step, m }: { step: Step; m: Message }) {
  const calm = useCalm()
  const all = givenIn(step)
  const over = (value(step, 'over') as string[] | undefined) ?? []
  const [left, setLeft] = useState<number[]>([])
  const [open, setOpen] = useState<number | null>(null)
  const [sent, setSent] = useState(false)
  const picked = all.map((_, n) => n).filter((n) => !left.includes(n))
  const reply = async (yes: boolean) => {
    setSent(true)
    await attempt(call('reply', { id: step.id, yes, ...(yes && { picked }) }))
    setSent(false)
  }
  return (
    <section className="ask-card threads-card" aria-label={text.agent.ask.label}>
      <div>
        <h2><Icon name="speech" />{t.title(all.length)}</h2>
        <p className="muted">{t.why(m.modelName ?? '', m.place === 'cloud')} {t.back}</p>
      </div>
      <ol>
        {all.map((x, n) => (
          <li key={n} data-left={left.includes(n)}>
            <div>
              <input type="checkbox" aria-label={t.take(x.name)} checked={!left.includes(n)} onChange={(e) => setLeft(e.target.checked ? left.filter((l) => l !== n) : [...left, n])} />
              <button type="button" aria-label={t.read(x.name)} aria-expanded={open === n} onClick={() => setOpen(open === n ? null : n)}>
                <span><b>{x.name}</b>{open !== n && <small>{x.chat ? t.goesOn : x.job}</small>}</span>
                <Icon name={open === n ? 'down' : 'right'} size={16} />
              </button>
            </div>
            {open === n && <p>{x.job}</p>}
          </li>
        ))}
      </ol>
      {over.length > 0 && <p className="muted">{t.over(all.length, over)}</p>}
      <div className="actions">
        <Button kind="main" disabled={!calm || sent || !picked.length} onClick={() => void reply(true)}>{t.start(picked.length)}</Button>
        <Button disabled={!calm || sent} onClick={() => void reply(false)}>{t.no}</Button>
      </div>
    </section>
  )
}
