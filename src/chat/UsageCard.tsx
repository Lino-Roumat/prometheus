import { useId, useLayoutEffect, useRef, useState } from 'react'
import { useApp } from '../store'
import type { Message } from '../types'
import { text } from '../text'

const t = text.usage

/** What an answer took: its speed under the answer, the rest when the person points at it. */
export function UsageCard({ m }: { m: Message }) {
  const [shown, show] = useState(false)
  const id = useId()
  const card = useRef<HTMLDivElement>(null)
  const model = useApp(s => s.sources?.find(x => x.models.some(item => item.key === m.model))?.models.find(item => item.key === m.model))
  const alias = useApp(s => m.model && s.settings.aliases?.[m.model])
  useLayoutEffect(() => {
    const box = card.current
    if (!box) return
    const place = () => {
      const r = box.parentElement!.getBoundingClientRect()
      box.style.left = Math.max(8, Math.min(innerWidth - box.offsetWidth - 8, r.left)) + 'px'
      const top = r.top > box.offsetHeight + 8 ? r.top - box.offsetHeight : r.bottom
      box.style.top = Math.max(8, Math.min(innerHeight - box.offsetHeight - 8, top)) + 'px'
    }
    place()
    window.addEventListener('resize', place)
    window.addEventListener('scroll', place, true)
    return () => {
      window.removeEventListener('resize', place)
      window.removeEventListener('scroll', place, true)
    }
  }, [shown])
  // older answers and stopped ones were not measured, and a guess would look like a fact
  if (!m.usage) return null
  const { input, output, context, limit, speed, inputGuessed, outputGuessed } = m.usage
  const either = inputGuessed || outputGuessed
  return (
    <div className="speed" onMouseEnter={() => show(true)} onMouseLeave={() => show(false)}
      onFocus={() => show(true)} onBlur={() => show(false)} onKeyDown={e => e.key === 'Escape' && show(false)}>
      <button type="button" className="quiet" aria-describedby={shown ? id : undefined} onClick={() => show(true)}>
        {speed == null ? t.title : t.speed((outputGuessed ? '≈' : '') + speed.toFixed(1))}
      </button>
      {shown && <div ref={card} id={id} role="tooltip" className="usage-card">
        <b>{alias || m.modelName}</b>
        <small>{[model?.sourceName, m.place && text.place[m.place], model?.id ?? (alias && m.modelName)].filter(Boolean).join(' · ')}</small>
        <div>{t.context} <b>{limit ? t.of(t.amount(context, either), limit) : t.amount(context, either)}</b></div>
        {!!limit && <progress max={limit} value={context} aria-label={t.context} />}
        <div>{t.input} <b>{t.amount(input, inputGuessed)}</b></div>
        <div>{t.output} <b>{t.amount(output, outputGuessed)}</b></div>
        <div>{t.total} <b>{t.amount(input + output, either)}</b></div>
        {m.totalMs != null && <div>{t.elapsed} <b>{t.seconds(m.totalMs)}</b></div>}
        <small>{t.note}{either && ` ${t.estimated}`}</small>
      </div>}
    </div>
  )
}
