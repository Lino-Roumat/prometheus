// How the steps look that put a card on the screen.

import type { Kind } from '../steps/field'
import { text } from '../text'
import { askedIn, quizIn } from './shapes'

const t = text.cards.steps

export const cardKinds: Record<string, Kind> = {
  ask_person: {
    mood: 'ask',
    now: () => t.asking,
    line: (s) => (s.state === 'done' || s.state === 'refused' ? t.asked(askedIn(s).questions.length) : t.notAsked),
  },
  give_quiz: {
    mood: 'speak',
    now: () => t.making,
    line: (s) => (s.state === 'done' ? t.made(quizIn(s).questions.length) : t.notMade),
  },
}
