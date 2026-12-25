// Picture for the tour of 1.17.1: what a model thinks, right under Thinking.

import { Steps } from '../steps/Steps'
import { text } from '../text'
import { Icon } from '../ui/Icon'
import { Nano } from '../ui/Nano'
import { answer, Asks, step } from './sample'

const t = text.tour.thinking
const [first, second] = t.thoughts

const m = answer({ thinking: first + second, steps: [{ ...step('web_search', { what: t.search, sources: t.found.map((title, n) => ({ n: n + 1, title, url: '' })) }), thinkingAt: first.length }] })

export const Thinking = () => (
  <>
    <Asks words={t.asked} />
    <div className="answer">
      <div className="status"><Nano mood="think" size={52} /><span className="step-line" data-live>{text.chat.thinking}<Icon name="down" size={16} /></span></div>
      <Steps m={m} live thinking />
    </div>
  </>
)
