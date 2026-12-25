import { useEffect, useRef, useState } from 'react'
import { useCalm } from '../agent/calm'
import { text } from '../text'
import { Icon } from '../ui/Icon'
import { Button } from '../ui/parts'
import type { Asked, Given } from './shapes'
import { useInView } from './view'
import './cards.css'

const t = text.cards.ask

/** Whether the click arrived. The next question comes with the news about the step. */
type Sent = Promise<boolean>

interface Questions {
  questions: Asked[]
  answers: Given[]
  onAnswer: (given: Given) => Sent
  onBack: () => Sent
}

/** One question at a time. A click answers it, unless several may be chosen. */
export function QuestionCard({ questions, answers, onAnswer, onBack }: Questions) {
  const at = answers.length
  const [writing, setWriting] = useState(false)
  const box = useInView<HTMLElement>(at, writing)
  const before = useRef(at)
  // the button that was pressed is gone, and the keyboard goes on from here
  useEffect(() => {
    if (before.current !== at && document.activeElement === document.body) box.current?.focus({ preventScroll: true })
    before.current = at
    setWriting(false)
  }, [at])
  const q = questions[at]
  if (!q) return null
  return (
    <section ref={box} tabIndex={-1} className="ask-card question-card" aria-label={t.label}>
      {/* each question begins anew, and a second click of a double click must not answer the next one */}
      <Question key={at} q={q} last={at === questions.length - 1} onOwn={setWriting} onAnswer={onAnswer} onBack={at > 0 ? onBack : null} count={questions.length > 1 ? text.cards.at(at + 1, questions.length) : null} />
    </section>
  )
}

function Question({ q, last, count, onOwn, onAnswer, onBack }: { q: Asked; last: boolean; count: string | null; onOwn: (writing: boolean) => void; onAnswer: Questions['onAnswer']; onBack: Questions['onBack'] | null }) {
  const [sent, setSent] = useState(false)
  const calm = useCalm() && !sent
  const [picked, setPicked] = useState<number[]>([])
  // without choices there are only their own words
  const [own, setOwn] = useState<string | null>(q.choices.length ? null : '')
  const words = own?.trim()
  const write = (words: string | null) => (setOwn(words), onOwn(words !== null))
  const go = async (what: () => Sent) => {
    setSent(true)
    if (!(await what())) setSent(false)
  }
  const pick = (n: number) => {
    if (!q.several) return void go(() => onAnswer({ picked: [n] }))
    setPicked(picked.includes(n) ? picked.filter((p) => p !== n) : [...picked, n].sort((a, b) => a - b))
  }
  const some = picked.length > 0 || !!words
  const send = () => { if (calm && some) void go(() => onAnswer({ ...(picked.length && { picked }), ...(words && { words }) })) }
  return (
    <>
      <div className="card-head">
        <h2>{q.question}</h2>
        {count && <small className="muted">{count}</small>}
        {q.several && <p className="muted">{t.several}</p>}
      </div>
      <div className="choices" role="group" aria-label={q.question}>
        {q.choices.map((c, n) => (
          <button key={n} type="button" className="choice" disabled={!calm} aria-pressed={q.several ? picked.includes(n) : undefined} onClick={() => pick(n)}>
            {q.several && <i className="tick">{picked.includes(n) && <Icon name="check" size={14} />}</i>}
            <span><b>{c.name}</b>{c.about && <small>{c.about}</small>}</span>
            {q.suggest === n && <em>{t.suggested}</em>}
          </button>
        ))}
        {own === null
          ? <button type="button" className="choice own" onClick={() => write('')}><Icon name="pen" /><span>{t.own}</span></button>
          : (
            <form className="choice own" onSubmit={(e) => { e.preventDefault(); send() }}>
              <Icon name="pen" />
              <input autoFocus={q.choices.length > 0} aria-label={t.ownBox} placeholder={t.ownBox} value={own} onChange={(e) => setOwn(e.target.value)} onKeyDown={(e) => { if (e.key === 'Escape' && q.choices.length) write(null) }} />
            </form>
          )}
      </div>
      <div className="actions">
        {onBack && <Button disabled={!calm} onClick={() => void go(onBack)}>{t.back}</Button>}
        <Button disabled={!calm} onClick={() => void go(() => onAnswer({}))}>{t.decide}</Button>
        {(q.several || own !== null) && <Button kind="main" disabled={!calm || !some} onClick={send}>{last ? t.send : t.next}</Button>}
      </div>
    </>
  )
}

/** What was asked, and what the person said. It stays in the chat, because the rest of the answer builds on it. */
export function Answered({ questions, answers }: { questions: Asked[]; answers: Given[] }) {
  if (!answers.length) return null
  const said = (q: Asked, a: Given) => [...(a.picked ?? []).map((n) => q.choices[n]?.name), a.words].filter(Boolean).join(', ')
  return (
    <dl className="answered" aria-label={t.answers}>
      {questions.slice(0, answers.length).map((q, n) => {
        const words = said(q, answers[n]!)
        return <div key={n}><dt>{q.question}</dt><dd>{words || <span className="muted">{t.left}</span>}</dd></div>
      })}
    </dl>
  )
}
