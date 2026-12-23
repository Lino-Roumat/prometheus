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
        <div>Context used <b>{stats ? prefix + stats.context.toLocaleString() : 'Unknown'}{limit ? ' / ' + limit.toLocaleString() : ''}</b></div>
        {!!limit && stats && <progress max={limit} value={stats.context} aria-label="Context used" />}
        <div>Input tokens <b>{stats ? prefix + stats.input.toLocaleString() : 'Unknown'}</b></div>
        <div>Output tokens <b>{prefix}{output.toLocaleString()}</b></div>
        {stats && <div>Total tokens <b>{prefix}{(stats.input + output).toLocaleString()}</b></div>}
        {m.totalMs != null && <div>Elapsed <b>{(m.totalMs / 1000).toFixed(1)} s</b></div>}
        <small>{stats ? 'Context shows the last request. Counts cover all rounds. Speed includes prompt processing.' : 'Estimated from saved text and total time. Request counts unavailable.'}
          {stats?.estimated && ' ≈ Estimated counts.'}</small>
      </div>}
    </div>
  )
}
