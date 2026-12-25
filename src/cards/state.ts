// What a click on a card does.

import { call } from '../host'
import { chosenEffort, chosenModel, webOn } from '../chosen'
import { send } from '../chat/send'
import { answered, attempt, get, notify, type State } from '../store'
import type { Message, OpenChat, Step } from '../types'
import { ASK, askedIn, type Given } from './shapes'

/** Null goes back to the question before. False when it did not arrive. */
export async function answerCard(step: Step, given: Given | null): Promise<boolean> {
  const s = get()
  // the model is only needed when nothing waits for the answers any more, so that it can go on with them
  const sent = { id: step.id, at: askedIn(step).answers.length, given, model: chosenModel(s)?.key ?? '', effort: chosenEffort(s), web: webOn(s) }
  const came = await attempt(call<OpenChat | null>('answer_card', sent).then((open) => ({ open })))
  if (came?.open) answered(came.open)
  return !!came
}

/** The step with this id, when it is one with questions that wait in the open chat. */
export const askedBy = (s: State, step?: string): Step | undefined => s.open?.messages.at(-1)?.steps.find((x) => x.id === step && x.tool === ASK)

/** Questions that wait when Prometheus closes are still there afterwards, as long as nothing came after them. */
export const stillOpen = (m: Message, step: Step, last: boolean, busy: boolean): boolean => {
  const { questions, answers } = askedIn(step)
  return last && !busy && step.state === 'stopped' && m.state === 'interrupted' && answers.length < questions.length
}

/** Says something in the chat for the person, from a button. */
export async function say(chatId: string, words: string) {
  const model = chosenModel(get())
  if (model) await send({ chatId, text: words, model }).catch(notify)
}
