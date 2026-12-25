import { useApp } from '../store'
import type { Message, Step } from '../types'
import { Answered, QuestionCard } from './QuestionCard'
import { QuizCard } from './QuizCard'
import { ASK, askedIn, QUIZ, quizIn } from './shapes'
import { answerCard, say, stillOpen } from './state'

interface In {
  m: Message
  last: boolean
  busy: boolean
}

const waits = ({ m, last, busy }: In, s: Step) => s.state === 'asking' || stillOpen(m, s, last, busy)
const asks = (m: Message) => m.steps.filter((s) => s.tool === ASK)

export const isAsking = (all: In) => asks(all.m).some((s) => waits(all, s))

/**
 * What was asked and what the person said, which is the end of an answer. Up to 1.19.0 the answer went on after it,
 * and there it stands `above` those words.
 */
export function Said({ above = false, ...all }: In & { above?: boolean }) {
  return asks(all.m).filter((s) => !waits(all, s) && above === !!all.m.body.slice(s.bodyAt).trim()).map((s) => <Answered key={s.id} {...askedIn(s)} />)
}

/** The questions that wait, below the words that led to them. */
export function Asking(all: In) {
  return asks(all.m).filter((s) => waits(all, s)).map((s) => (
    <QuestionCard key={s.id} {...askedIn(s)} onAnswer={(given) => answerCard(s, given)} onBack={() => answerCard(s, null)} />
  ))
}

/** A quiz can be answered at any time, also much later. */
export function Quizzes({ m, last, busy }: In) {
  const chat = useApp((s) => s.open?.chat.id)
  return m.steps.filter((s) => s.tool === QUIZ && s.state === 'done').map((s) => (
    <QuizCard key={s.id} {...quizIn(s)} onAnswer={(n) => answerCard(s, { picked: [n] })} onSay={last && !busy && chat ? (words) => void say(chat, words) : null} />
  ))
}
