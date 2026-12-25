import { useId, useLayoutEffect, useRef, useState } from 'react'
import { onPhone } from '../phone/on'
import { useApp } from '../store'
import type { Message } from '../types'
import { text } from '../text'

const t = text.usage

/** How much of the model's memory may be used before the card warns. */
const NEARLY_FULL = .8

/** One bar, filled in parts from the left: each is a share of the whole. */
const Bar = ({ parts }: { parts: number[] }) => (
  <div className="usage-bar" aria-hidden>{parts.map((part, i) => <i key={i} style={{ width: `${Math.min(100, part * 100).toFixed(1)}%` }} />)}</div>
)

/** What an answer took: its speed under the answer, the rest when the person points at it, or taps it on a phone. */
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
  const total = input + output
  const rate = speed == null ? null : (outputGuessed ? '≈' : '') + speed.toFixed(1)
  return (
    <div className="speed" onMouseEnter={() => show(true)} onMouseLeave={() => !onPhone && show(false)}
      onFocus={() => show(true)} onBlur={() => show(false)} onKeyDown={e => e.key === 'Escape' && show(false)}>
      <button type="button" className="quiet" aria-describedby={shown ? id : undefined} onClick={() => show(true)}>
        {rate ? t.speed(rate) : t.title}
      </button>
      {shown && <div ref={card} id={id} role="tooltip" className="usage-card">
        <b>{alias || m.modelName}</b>
        <small>{[model?.sourceName, m.place && text.place[m.place], model?.id ?? (alias && m.modelName)].filter(Boolean).join(' · ')}</small>
        {rate && <div className="usage-rate"><b>{rate}</b><span>{t.perSecond}</span></div>}
        {!!limit && <div className="usage-row">
          <div><span>{t.context}</span><b>{t.of(t.amount(context, either), limit)}</b></div>
          <Bar parts={[context / limit]} />
          <small>{context / limit > NEARLY_FULL ? t.full : t.room}</small>
        </div>}
        {total > 0 && <div className="usage-row">
          <div><span>{t.used}</span><b>{t.amount(total, either)}</b></div>
          <Bar parts={[input / total, output / total]} />
          <small>{t.usedAbout(t.amount(input, inputGuessed), t.amount(output, outputGuessed))}</small>
        </div>}
        {either && <small>{t.estimated}</small>}
        {m.totalMs != null && <div className="usage-time"><span>{t.worked}</span><b>{t.seconds(m.totalMs)}</b></div>}
        {m.thinkingMs != null && <div className="usage-time"><span>{t.thought}</span><b>{t.seconds(m.thinkingMs)}</b></div>}
      </div>}
    </div>
  )
}
