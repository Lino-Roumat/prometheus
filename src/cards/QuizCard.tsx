import { useEffect, useRef, useState } from 'react'
import { useCalm } from '../agent/calm'
import { text } from '../text'
import { Icon } from '../ui/Icon'
import { Button } from '../ui/parts'
import type { Test } from './shapes'
import { useInView } from './view'
import './cards.css'

const t = text.cards.quiz
const LETTERS = 'ABCDEFGH'

/** A square for each question: how it went, and where the person is. */
function Squares({ questions, answers, at }: { questions: Test[]; answers: number[]; at: number }) {
  return <div className="squares" aria-hidden>{questions.map((q, n) => <i key={n} data-went={n < answers.length ? (answers[n] === q.right ? 'right' : 'wrong') : undefined} data-now={n === at} />)}</div>
}

interface Quiz {
  title: string
  questions: Test[]
  answers: number[]
  /** The question it begins with. Without it, the one after the last answer. */
  from?: number
  /** Whether the click arrived. */
  onAnswer: (choice: number) => Promise<boolean>
  /** Sends these words as the next question. Null while something else is being written. */
  onSay: ((words: string) => void) | null
}

export function QuizCard({ title, questions, answers, from = answers.length, onAnswer, onSay }: Quiz) {
  // after a click the question stays, to show what was right
  const [at, setAt] = useState(from)
  const q = questions[at]
  const box = useInView<HTMLElement>(at, answers.length)
  return (
    <section ref={box} className="ask-card quiz-card" aria-label={t.label}>
      <div className="quiz-top"><b>{title || t.label}</b><Squares questions={questions} answers={answers} at={at} />{q && <small className="muted">{t.question(at + 1, questions.length)}</small>}</div>
      {q
        ? <One key={at} q={q} chosen={answers[at] ?? null} last={at === questions.length - 1} onAnswer={onAnswer} onNext={() => setAt(at + 1)} />
        : <Score questions={questions} answers={answers} onSay={onSay} />}
    </section>
  )
}

function One({ q, chosen: noted, last, onAnswer, onNext }: { q: Test; chosen: number | null; last: boolean; onAnswer: Quiz['onAnswer']; onNext: () => void }) {
  // what was right shows at once, before the click is noted
  const [clicked, setClicked] = useState<number | null>(null)
  const chosen = noted ?? clicked
  const choose = async (n: number) => {
    setClicked(n)
    if (!(await onAnswer(n))) setClicked(null)
  }
  const calm = useCalm()
  const done = chosen !== null
  const went = (n: number) => (!done ? undefined : n === q.right ? 'right' : n === chosen ? 'wrong' : 'other')
  return (
    <>
      <h2>{q.question}</h2>
      <div className="choices" role="group" aria-label={q.question}>
        {q.choices.map((c, n) => (
          <button key={n} type="button" className="choice" disabled={!calm || done} data-went={went(n)} onClick={() => void choose(n)}>
            <i className="letter">{went(n) === 'right' ? <Icon name="check" size={16} /> : went(n) === 'wrong' ? <Icon name="close" size={16} /> : LETTERS[n]}</i>
            <span>{c}</span>
          </button>
        ))}
      </div>
      {done && (
        <div className="quiz-why" role="status">
          <p><b data-went={chosen === q.right ? 'right' : 'wrong'}>{chosen === q.right ? t.right : t.wrong}.</b> {q.why}</p>
          <Next words={last ? t.end : t.next} onClick={onNext} />
        </div>
      )}
    </>
  )
}

/** It comes where a finger may still be tapping, so it waits a moment too. Then Enter is enough. */
function Next({ words, onClick }: { words: string; onClick: () => void }) {
  const calm = useCalm()
  const box = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (calm) box.current!.querySelector('button')!.focus({ preventScroll: true })
  }, [calm])
  return <div ref={box}><Button kind="main" disabled={!calm} onClick={onClick}>{words}</Button></div>
}

function Score({ questions, answers, onSay }: { questions: Test[]; answers: number[]; onSay: Quiz['onSay'] }) {
  const [open, setOpen] = useState<number | null>(null)
  const right = questions.filter((q, n) => q.right === answers[n]).length
  return (
    <>
      <div><h2 className="score">{t.score(right, questions.length)}</h2><p className="muted">{t.praise(right, questions.length)}</p></div>
      <ol className="quiz-all">
        {questions.map((q, n) => {
          const well = answers[n] === q.right
          return (
            <li key={n}>
              <button type="button" aria-expanded={open === n} onClick={() => setOpen(open === n ? null : n)}>
                <i data-went={well ? 'right' : 'wrong'}><Icon name={well ? 'check' : 'close'} size={16} /></i>
                <span>{q.question}</span>
                <Icon name={open === n ? 'down' : 'right'} size={16} />
              </button>
              {open === n && <p><b>{q.choices[q.right]}</b>{!well && <span className="muted">{t.you(q.choices[answers[n]!] ?? '')}</span>}{q.why && <span>{q.why}</span>}</p>}
            </li>
          )
        })}
      </ol>
      {onSay && (
        <div className="actions">
          <Button kind="main" onClick={() => onSay(t.moreAsk)}>{t.more}</Button>
          {right < questions.length && <Button onClick={() => onSay(t.explainAsk)}>{t.explain}</Button>}
        </div>
      )}
    </>
  )
}
