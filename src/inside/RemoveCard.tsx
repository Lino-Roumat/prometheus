import { useState } from 'react'
import { useCalm } from '../agent/calm'
import { call } from '../host'
import { field, value } from '../steps/field'
import { attempt } from '../store'
import { text } from '../text'
import type { Step } from '../types'
import { Icon } from '../ui/Icon'
import { Button } from '../ui/parts'
import './inside.css'

const t = text.did.ask

interface Ask {
  items: { name: string; about: Parameters<typeof t.about>[0] }[]
  /** The chat it is asked in is among them. */
  here: boolean
}

/** What a model would archive or delete. The person can leave out some of it. */
export function RemoveCard({ step }: { step: Step }) {
  const calm = useCalm()
  const { items, here } = value(step, 'ask') as Ask
  const [what, how] = [field(step, 'what') ?? '', field(step, 'how') ?? '']
  const [left, setLeft] = useState<number[]>([])
  const [sent, setSent] = useState(false)
  const picked = items.map((_, n) => n).filter((n) => !left.includes(n))
  const reply = async (yes: boolean) => {
    setSent(true)
    await attempt(call('reply', { id: step.id, yes, ...(yes && { picked }) }))
    setSent(false)
  }
  const several = items.length > 1
  return (
    <section className="ask-card remove-card" aria-label={text.agent.ask.label}>
      <div>
        <h2><Icon name={how === 'archive' ? 'box' : 'bin'} />{t.title(what, how, items.length)}</h2>
        <p className="muted">{t.why(what, how, items.length)}</p>
      </div>
      <ul>
        {items.map((x, n) => (
          <li key={n} data-left={left.includes(n)}>
            <label>
              {several && <input type="checkbox" aria-label={t.take(x.name)} checked={!left.includes(n)} onChange={(e) => setLeft(e.target.checked ? left.filter((l) => l !== n) : [...left, n])} />}
              <span><b>{x.name}</b>{t.about(x.about) && <small>{t.about(x.about)}</small>}</span>
            </label>
          </li>
        ))}
      </ul>
      {here && how === 'delete' && <p className="muted">{t.here(what)}</p>}
      <div className="actions">
        <Button kind={how === 'archive' ? 'main' : 'danger'} disabled={!calm || sent || !picked.length} onClick={() => void reply(true)}>{t.yes(what, how, picked.length, items.length)}</Button>
        <Button disabled={!calm || sent} onClick={() => void reply(false)}>{t.no(items.length)}</Button>
      </div>
    </section>
  )
}
