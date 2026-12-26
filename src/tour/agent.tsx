// The same steps as in a linked project, with sample results.
import { Steps } from '../steps/Steps'
import { text } from '../text'
import type { Message, Step } from '../types'

function Example({ items }: { items: [string, object][] }) {
  const steps: Step[] = items.map(([tool, shown], i) => ({
    id: String(i), round: 1, tool, shown, state: 'done', bodyAt: 0, thinkingAt: 0, totalMs: 20,
  }))
  const m = { body: '', thinking: '', steps } as unknown as Message
  return <div className="answer"><Steps m={m} live={false} thinking={false} /></div>
}

export const Reading = () => <Example items={[
  ['list_files', { count: 8 }],
  ['read_file', { path: 'menu.js', from: 1, to: 42, of: 42 }],
  ['read_file', { path: 'menu.js', from: 1, to: 42, of: 42, reused: true }],
]} />

export const Searching = () => <Example items={[
  ['find_text', { text: text.tour.agent.sample, from: 1, to: 40, count: 62, files: 6 }],
  ['read_file', { path: 'recipe.js', from: 41, to: 62, of: 62 }],
]} />
