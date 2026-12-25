import { useApp } from '../store'
import { told } from '../steps/say'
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

/** What was asked in this answer and what the person said, above the words that build on it. */
export function Said(all: In) {
  return asks(all.m).filter((s) => !waits(all, s)).map((s) => <Answered key={s.id} {...askedIn(s)} />)
}

/** The questions that wait, below the words that led to them. `closed` when the steps are, where those words may be. */
export function Asking({ closed, ...all }: In & { closed: boolean }) {
  return asks(all.m).filter((s) => waits(all, s)).map((s) => {
    const words = closed && told(all.m).before.get(all.m.steps.indexOf(s))
    return (
      <div key={s.id} className="asking">
        {words && <p>{words}</p>}
        <QuestionCard {...askedIn(s)} onAnswer={(given) => answerCard(s, given)} onBack={() => answerCard(s, null)} />
      </div>
    )
  })
}

/** A quiz can be answered at any time, also much later. */
export function Quizzes({ m, last, busy }: In) {
  const chat = useApp((s) => s.open?.chat.id)
  return m.steps.filter((s) => s.tool === QUIZ && s.state === 'done').map((s) => (
    <QuizCard key={s.id} {...quizIn(s)} onAnswer={(n) => answerCard(s, { picked: [n] })} onSay={last && !busy && chat ? (words) => void say(chat, words) : null} />
  ))
}
