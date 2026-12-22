import { useEffect, useState } from 'react'
import { call } from '../host'
import { attempt, get, refreshOpen, set, useApp } from '../store'
import { text } from '../text'
import type { MemoryStep, Message } from '../types'
import { Icon } from '../ui/Icon'

const t = text.memory

/** True for a moment after something was remembered, so Nano can show it. */
export function useJustSaved(messageId: string): boolean {
  const saved = useApp((s) => s.justSaved === messageId)
  useEffect(() => {
    if (!saved) return
    const end = setTimeout(() => get().justSaved === messageId && set({ justSaved: null }), 5400)
    return () => clearTimeout(end)
  }, [saved, messageId])
  return saved
}

/** The step that says something was remembered, with what it was one click away. */
export function MemoryNote({ m, step }: { m: Message; step: MemoryStep }) {
  const [open, setOpen] = useState(false)
  const undo = async () => {
    set({ justSaved: null })
    if ((await attempt(call('unlearn', { id: m.id }))) !== null) await refreshOpen(m.chatId)
  }
  const words = <><Icon name="check" /><span>{t.step(step)}</span></>
  return (
    <div className="steps memory-step">
      <div>
        {step.facts.length > 0
          ? <button type="button" className="step" aria-expanded={open} onClick={() => setOpen(!open)}>{words}<Icon name={open ? 'down' : 'right'} size={16} /></button>
          : <span>{words}</span>}
        {step.canUndo && <button type="button" className="undo" onClick={() => void undo()}>{t.undo}</button>}
      </div>
      {open && step.facts.length > 0 && <ul>{step.facts.map((f) => <li key={f}>{f}</li>)}</ul>}
    </div>
  )
}
