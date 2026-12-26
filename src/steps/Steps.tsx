import { useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { text } from '../text'
import type { Message, Step } from '../types'
import { Icon, type IconName } from '../ui/Icon'
import { value } from './field'
import { kindOf } from './kinds'
import { isPass } from './max'
import { thoughtsIn, told } from './say'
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

function Group({ steps, wrote }: { steps: Step[]; wrote?: string }) {
  const s = steps.at(-1)!
  const kind = kindOf(s)
  const icon = !ended(s) ? null : s.state === 'done' ? 'check' : 'close'
  const doing = (kind.doing ?? kind.now)(s)
  const words = s.state === 'running' ? doing : s.state === 'stopped' ? `${doing}, ${t.stopped}` : steps.length > 1 ? kind.together!(steps) : kind.line(s)
  const inside = steps.length > 1 ? steps.map((one) => <Group key={one.id} steps={[one]} />) : kind.more?.(s)
  const more = wrote ? <>{inside}<Thoughts words={wrote} now={false} /></> : inside
  const reused = steps.filter((one) => value(one, 'reused') === true).length
  return <Row icon={icon} words={reused ? <>{words} · {t.reused(reused)}</> : words} more={more} />
}

interface Part {
  /** The place of its first step. What was thought after the last step has the place of the next one. */
  at: number
  thought?: string
  said?: string
  steps: Step[]
  /** What was thought and written in a pass of Max that is over. There are many, so each opens under its line. */
  wrote?: string
}

/** Everything in the order it happened. Steps of the same kind that follow each other are one, as long as there were no words between them. */
function partsOf(m: Message): Part[] {
  const said = told(m).before
  const thoughts = thoughtsIn(m)
  const out: Part[] = []
  /** Puts what was thought before this place where it belongs, and gives back what stands there on its own. */
  const alone = (at: number) => {
    const [thought, before] = [thoughts.get(at), m.steps[at - 1]]
    if (!thought || !isPass(before) || !ended(before!)) return thought
    out.at(-1)!.wrote = thought
  }
  m.steps.forEach((s, at) => {
    const words = { thought: alone(at), said: said.get(at) }
    const quiet = !words.thought && !words.said
    // one that asks has a card of its own
    const apart = s.state === 'waiting' || s.state === 'asking'
    const last = out.at(-1)?.steps
    const joins = quiet && last?.[0]?.tool === s.tool && kindOf(s).together && s.state === 'done' && last[0].state === 'done'
    if (apart && quiet) return
    if (joins) last.push(s)
    else out.push({ at, ...words, steps: apart ? [] : [s] })
  })
  const thought = alone(m.steps.length)
  if (thought) out.push({ at: m.steps.length, thought, steps: [] })
  return out
}

/** What the model thought. While it thinks, the newest words stay in view, until the person scrolls up to read. */
function Thoughts({ words, now }: { words: string; now: boolean }) {
  const box = useRef<HTMLDivElement>(null)
  const follow = useRef(now)
  const before = useRef(0)
  useLayoutEffect(() => {
    if (follow.current) box.current!.scrollTop = box.current!.scrollHeight
  }, [words])
  const scrolled = () => {
    const b = box.current!
    if (b.scrollTop < before.current - 2) follow.current = false
    else if (now && b.scrollHeight - b.scrollTop - b.clientHeight < 20) follow.current = true
    before.current = b.scrollTop
  }
  return <div ref={box} className="thoughts" role="group" aria-label={text.chat.thoughts} onScroll={scrolled}>{words}</div>
}

/** What the model thought and did before and between its words. Shown while it works, one click away afterwards. */
export function Steps({ m, live, thinking }: { m: Message; live: boolean; thinking: boolean }) {
  const [all, setAll] = useState(false)
  const parts = partsOf(m)
  const hidden = live && !all ? Math.max(0, parts.length - LATEST) : 0
  return (
    <div className="steps">
      {hidden > 0 && <button type="button" className="step" onClick={() => setAll(true)}><i /><span>{t.earlier(hidden)}</span></button>}
      {parts.slice(hidden).map((p) => (
        <div key={p.at}>
          {p.thought && <Thoughts words={p.thought} now={thinking && p.at === m.steps.length} />}
          {p.said && <p className="said">{p.said}</p>}
          {p.steps.some((s) => value(s, 'copied')) && <Row icon="check" words={text.agent.steps.copied} more={null} />}
          {p.steps.length > 0 && <Group steps={p.steps} wrote={p.wrote} />}
        </div>
      ))}
    </div>
  )
}
