import { onPhone } from '../phone/on'
import { en } from './en'
import { explain as say } from './problems'

/** On a phone, "this PC" is the one at home. */
const there = (words: string) => words.replaceAll('this PC', 'your PC')
function forPhone<T>(words: T): T {
  if (typeof words === 'string') return there(words) as T
  if (typeof words === 'function') return ((...given: unknown[]) => forPhone(words(...given))) as T
  if (Array.isArray(words)) return words.map(forPhone) as T
  if (words && typeof words === 'object') return Object.fromEntries(Object.entries(words).map(([k, v]) => [k, forPhone(v)])) as T
  return words
}

// Prometheus is in English for now. The choice of language will be made here.
export const text = onPhone ? forPhone(en) : en
export const explain = onPhone ? forPhone(say) : say
export { inSettings } from './problems'
