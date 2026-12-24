import { field, value } from '../steps/field'
import { text } from '../text'
import type { Message, Step } from '../types'
import { Icon, type IconName } from '../ui/Icon'
import { Button } from '../ui/parts'
import { openLink } from './state'
import './github.css'

const t = text.github.sent

/** The icon, what was done, and to what. */
function row(s: Step): [IconName, string, string | null] {
  const n = value(s, 'number') as number
  const change = field(s, 'change') as keyof typeof t.changed
  switch (s.tool) {
    case 'open_pull_request': return ['pull', t.pull(n), field(s, 'title')]
    case 'merge_pull_request': return ['pull', t.merged(n), field(s, 'title')]
    case 'create_repository': return ['plus', t.created, field(s, 'repo')]
    case 'change_repository': return [change === 'make_public' ? 'globe' : change === 'make_private' ? 'lock' : 'box', t.changed[change], field(s, 'repo')]
    default: return ['speech', value(s, 'new') === true ? t.issue(n) : t.comment(value(s, 'pull') === true, n), field(s, 'title')]
  }
}

/** What an answer sent to GitHub, with the way there. */
export function Sent({ m }: { m: Message }) {
  // a pull request that was added to several times is one line, with its last words
  const line = (s: Step) => `${field(s, 'url')} ${field(s, 'change') ?? ''}`
  const sent = new Map(m.steps.filter((s) => s.state === 'done' && value(s, 'sent') === true && field(s, 'url')).map((s) => [line(s), s]))
  if (!sent.size) return null
  return (
    <section className="sent" aria-label={t.label}>
      {[...sent].map(([key, s]) => {
        const [icon, what, to] = row(s)
        return (
          <div key={key}>
            <Icon name={icon} />
            <div><b>{what}</b><span className="muted">{to}</span></div>
            <Button onClick={() => openLink(field(s, 'url')!)}>{t.open}</Button>
          </div>
        )
      })}
    </section>
  )
}
