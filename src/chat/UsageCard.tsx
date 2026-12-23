import { useId, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { usage, useApp } from '../store'
import type { Message } from '../types'
import { text } from '../text'

// Older answers have no provider measurements. Only estimate the text we actually have.
function estimate(words: string) {
  let units = 0
  for (const c of words) units += c.codePointAt(0)! < 0x250 ? 2 : 7
  return Math.ceil(units / 7)
}

export function UsageCard({ m }: { m: Message }) {
  const [shown, show] = useState(false)
  const id = useId()
  const card = useRef<HTMLDivElement>(null)
  const model = useApp(s => s.sources?.find(x => x.models.some(item => item.key === m.model))?.models.find(item => item.key === m.model))
  const alias = useApp(s => m.model && s.settings.aliases?.[m.model])
  const stats = m.state === 'done' ? usage.get(m.id) : undefined
  const output = useMemo(() => stats?.output ?? estimate(m.body + m.thinking), [stats, m.body, m.thinking])
  const ms = stats?.elapsed ?? m.totalMs
  const rate = ms && output ? (output * 1000 / ms).toFixed(1) : null
  const limit = stats?.limit ?? model?.memory
  const prefix = stats && !stats.estimated ? '' : '≈'
  const input = stats?.input
  const total = input != null ? input + output : null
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
  return (
    <div className="speed" onMouseEnter={() => show(true)} onMouseLeave={() => show(false)}
      onFocus={() => show(true)} onBlur={() => show(false)} onKeyDown={e => e.key === 'Escape' && show(false)}>
      <button type="button" className="quiet" aria-describedby={shown ? id : undefined} onClick={() => show(true)}>
        {rate ? prefix + rate + ' tokens/s' : 'Token usage'}
      </button>
      {shown && <div ref={card} id={id} role="tooltip" className="usage-card">
        <b>{alias || m.modelName}</b>
        <small>{[model?.sourceName, m.place && text.place[m.place], model?.id ?? (alias && m.modelName)].filter(Boolean).join(' · ')}</small>
        {rate && <div className="usage-rate"><b>{prefix}{rate}</b><span>tokens per second</span></div>}
        {!!limit && stats && <div className="usage-row">
          <div><span>Context used</span><b>{prefix}{stats.context.toLocaleString()} / {limit.toLocaleString()}</b></div>
          <div className="usage-bar"><i style={{ width: `${Math.min(100, (stats.context / limit) * 100).toFixed(1)}%` }} /></div>
          <small>{stats.context / limit > .8 ? 'The memory is nearly full. Older rounds are shortened from here on.' : 'There is room for a longer conversation.'}</small>
        </div>}
        {total != null && <div className="usage-row">
          <div><span>Tokens used</span><b>{prefix}{total.toLocaleString()}</b></div>
          <div className="usage-bar">
            <i style={{ width: `${((input! / total) * 100).toFixed(1)}%`, background: 'var(--mu)' }} />
            <i style={{ width: `${((output / total) * 100).toFixed(1)}%`, background: 'var(--kw)' }} />
          </div>
          <small>Grey is what you and the project gave. Blue is what the model wrote.</small>
        </div>}
        {(!total || !limit) && <small>{stats ? 'Counts cover all rounds. Speed includes prompt processing. Context shows the last request.' : 'Estimated from saved text and total time. Request counts unavailable.'}
          {stats?.estimated && ' ≈ Estimated counts.'}</small>}
        {ms != null && <div className="usage-time"><span>Worked for</span><b>{(ms / 1000).toFixed(1)} s</b></div>}
      </div>}
    </div>
  )
}