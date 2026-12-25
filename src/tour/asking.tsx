// Pictures for the tour of 1.19.0: a question with choices, and a quiz. They are the real cards, with sample words.

import { QuestionCard } from '../cards/QuestionCard'
import { QuizCard } from '../cards/QuizCard'
import { text } from '../text'

const t = text.tour.asking
const no = async () => false

const game = { question: t.which, suggest: 0, choices: t.games.map(([name, about]) => ({ name, about })) }

export const Question = () => <QuestionCard questions={[game]} answers={[]} onAnswer={no} onBack={no} />

const { question, choices, right, why } = t.river
const river = { question, choices: [...choices], right, why }

/** Right after a click on a wrong choice. */
export const Quiz = () => <QuizCard title={t.china} questions={Array(5).fill(river)} answers={[right, right, 0]} from={2} onAnswer={no} onSay={null} />
