import { useState, type ReactNode } from 'react'
import { text } from '../text'
import type { Message, Step } from '../types'
import { Icon, type IconName } from '../ui/Icon'
import { value } from './field'
import { kindOf } from './kinds'
import { told } from './say'
import './steps.css'

const t = text.steps
/** While it works, only the latest are shown, so the words beside Nano stay in view. */
const LATEST = 8

const ended = (s: Step) => s.state !== 'running'

function Row({ icon, words, more }: { icon: IconName | null; words: ReactNode; more: ReactNode }) {
  const [open, setOpen] = useState(false)
  const inside = <>{icon ? <Icon name={icon} /> : <i />}<span>{words}</span></>
  if (!more) return <div className="step">{inside}</div>
  return (
    <>
      <button type="button" className="step" aria-expanded={open} onClick={() => setOpen(!open)}>
        {inside}
        <Icon name={open ? 'down' : 'right'} size={16} />
      </button>
      {open && <div className="step-more">{more}</div>}
    </>
  )
}

function Group({ steps }: { steps: Step[] }) {
  const s = steps.at(-1)!
  const kind = kindOf(s)
  const icon = !ended(s) ? null : s.state === 'done' ? 'check' : 'close'
  const doing = (kind.doing ?? kind.now)(s)
  const words = s.state === 'running' ? doing : s.state === 'stopped' ? `${doing}, ${t.stopped}` : steps.length > 1 ? kind.together!(steps) : kind.line(s)
  const more = steps.length > 1 ? steps.map((one) => <Group key={one.id} steps={[one]} />) : kind.more?.(s)
  return <Row icon={icon} words={words} more={more} />
}

/** Puts steps of the same kind that follow each other together, as long as nothing was said between them. */
function group(steps: Step[], said: Map<number, string>): { at: number; steps: Step[] }[] {
  const out: { at: number; steps: Step[] }[] = []
  steps.forEach((s, at) => {
    // one that asks has a card of its own
    if (s.state === 'waiting' || s.state === 'asking') return
    const last = out.at(-1)
    const joins = last && !said.has(at) && last.steps[0]!.tool === s.tool && kindOf(s).together && s.state === 'done' && last.steps[0]!.state === 'done'
    if (joins) last.steps.push(s)
    else out.push({ at, steps: [s] })
  })
  return out
}

function Thoughts({ m, now }: { m: Message; now: boolean }) {
  const words = now || m.thinkingMs === null ? text.chat.thoughtsNow : text.chat.thought(m.thinkingMs)
  return <Row icon={now ? null : 'check'} words={words} more={<div className="thoughts">{m.thinking.trim()}</div>} />
}

/** What the model did before and between its words. Shown while it works, one click away afterwards. */
export function Steps({ m, live, thinking }: { m: Message; live: boolean; thinking: boolean }) {
  const [all, setAll] = useState(false)
  const said = told(m).before
  const rows = group(m.steps, said)
  const hidden = live && !all ? Math.max(0, rows.length - LATEST) : 0
  return (
    <div className="steps">
      {m.thinking.trim() && <Thoughts m={m} now={thinking} />}
      {hidden > 0 && <button type="button" className="step" onClick={() => setAll(true)}><i /><span>{t.earlier(hidden)}</span></button>}
      {rows.slice(hidden).map((r) => (
        <div key={m.steps[r.at]!.id}>
          {said.has(r.at) && <p className="said">{said.get(r.at)}</p>}
          {r.steps.some((s) => value(s, 'copied')) && <Row icon="check" words={text.agent.steps.copied} more={null} />}
          <Group steps={r.steps} />
        </div>
      ))}
    </div>
  )
}
