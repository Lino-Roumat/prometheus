import { shell } from '../host'
import { attempt } from '../store'
import { text } from '../text'
import type { Message, WebSource } from '../types'
import { lookedUp, siteOf, type Named } from './sources'

const t = text.web

/** One page, opened in the person's own browser. */
export function SourceLine({ s, label }: { s: WebSource; label?: number }) {
  return (
    <li>
      {label && <span>{label}</span>}
      <a href={s.url} title={s.url} onClick={(e) => { e.preventDefault(); void attempt(shell('open_link', { url: s.url })) }}>{s.title}</a>
      <small>{siteOf(s.url)}</small>
    </li>
  )
}

/** The pages an answer leans on, under it. */
export function Sources({ list }: { list: Named[] }) {
  return (
    <section className="sources" aria-label={t.sources}>
      <h3>{t.sources}</h3>
      <ul>{list.map((s) => <SourceLine key={s.n} s={s} label={s.label} />)}</ul>
    </section>
  )
}

/** Says when the free searches ran out, without having to open the steps. */
export function WebNote({ m }: { m: Message }) {
  const out = lookedUp(m).some((l) => l.problem?.code === 'web_used_up')
  return out && <p className="note">{t.usedUp}</p>
}
