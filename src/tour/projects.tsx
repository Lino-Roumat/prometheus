// Pictures for the tour of 1.13.0, the Projects update.

import { useEffect, useState } from 'react'
import type { Stand } from '../threads/order'
import { useApp } from '../store'
import { text } from '../text'
import { ThreadsCard } from '../threads/ThreadsCard'
import { StandNote } from '../threads/Threads'
import type { Message, Step } from '../types'
import { Icon } from '../ui/Icon'

const t = text.tour.projects

const shown = { threads: t.threads.map(([name, job]) => ({ name, job, chat: null })) }

/** The list a person sees before threads start. */
export const Proposed = () => <ThreadsCard step={{ id: '', shown } as unknown as Step} m={{ modelName: t.model, place: 'local' } as Message} />

const BEATS: [Stand, Stand, Stand][] = [
  ['working', 'waiting', 'waiting'],
  ['done', 'working', 'waiting'],
  ['done', 'done', 'working'],
  ['done', 'done', 'done'],
]

/** Threads that take their turns, and what they found coming back. Kept still, it shows the end. */
export function Working() {
  const still = useApp((s) => s.settings.animate === false) || matchMedia('(prefers-reduced-motion: reduce)').matches
  const [beat, setBeat] = useState(0)
  useEffect(() => {
    const wait = setInterval(() => setBeat((b) => (b + 1) % (BEATS.length + 1)), 1100)
    return () => clearInterval(wait)
  }, [])
  // the end stays a little longer
  const stands = BEATS[still ? BEATS.length - 1 : Math.min(beat, BEATS.length - 1)]!
  const back = stands.every((s) => s === 'done')
  return (
    <>
      <section className="started">
        {t.threads.map(([name], n) => <div key={name} className="started-line"><button type="button"><span>{name}</span><StandNote stand={stands[n]!} /><Icon name="right" size={16} /></button></div>)}
      </section>
      <div className="back-from" style={{ visibility: back ? 'visible' : 'hidden' }}>
        <span className="muted">{text.threads.back}</span>
        {t.threads.map(([name]) => <span key={name} className="chip"><Icon name="check" size={16} /><span>{name}</span></span>)}
      </div>
    </>
  )
}

/** An answer, and the button under it. */
export const Branching = () => (
  <>
    <div className="question"><div className="bubble">{t.question}</div></div>
    <article className="answer">
      <p>{t.answer}</p>
      <div className="under">
        {(['copy', 'redo'] as const).map((icon) => <span key={icon} className="icon-button"><Icon name={icon} /></span>)}
        <span className="tour-here"><Icon name="branch" />{text.threads.branchHere}</span>
      </div>
    </article>
  </>
)
