import { field, value } from '../steps/field'
import { text } from '../text'
import type { Message, Step } from '../types'
import { Icon } from '../ui/Icon'
import { Button } from '../ui/parts'
import { openLink } from './state'
import './github.css'

const t = text.github.sent

function name(s: Step) {
  const n = value(s, 'number') as number
  if (s.tool === 'open_pull_request') return t.pull(n)
  return value(s, 'new') === true ? t.issue(n) : t.comment(value(s, 'pull') === true, n)
}

/** What an answer sent to GitHub, with the way there. */
export function Sent({ m }: { m: Message }) {
  // a pull request that was added to several times is one line, with its last words
  const sent = new Map(m.steps.filter((s) => s.state === 'done' && value(s, 'sent') === true && field(s, 'url')).map((s) => [field(s, 'url')!, s]))
  if (!sent.size) return null
  return (
    <section className="sent" aria-label={t.label}>
      {[...sent].map(([url, s]) => (
        <div key={url}>
          <Icon name={s.tool === 'open_pull_request' ? 'pull' : 'speech'} />
          <div><b>{name(s)}</b><span className="muted">{field(s, 'title')}</span></div>
          <Button onClick={() => openLink(url)}>{t.open}</Button>
        </div>
      ))}
    </section>
  )
}
