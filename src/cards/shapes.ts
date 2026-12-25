// What the core sends with a step that asks the person something, see core/src/cards.

import { value } from '../steps/field'
import type { Step } from '../types'

export const ASK = 'ask_person'
export const QUIZ = 'give_quiz'

export interface Choice {
  name: string
  about?: string
}

export interface Asked {
  question: string
  choices: Choice[]
  /** More than one may be chosen. */
  several?: boolean
  /** The place of the one the model would take. */
  suggest?: number
}

/** The places of what was chosen, or the person's own words. With neither, it is left to the model. */
export interface Given {
  picked?: number[]
  words?: string
}

export interface Test {
  question: string
  choices: string[]
  right: number
  why?: string
}

/** The answers are given in order, so the question after them is the one on the screen. */
export const askedIn = (s: Step) => ({ questions: (value(s, 'questions') as Asked[] | undefined) ?? [], answers: (value(s, 'answers') as Given[] | undefined) ?? [] })
export const quizIn = (s: Step) => ({ title: (value(s, 'title') as string | undefined) ?? '', questions: (value(s, 'questions') as Test[] | undefined) ?? [], answers: (value(s, 'answers') as number[] | undefined) ?? [] })
