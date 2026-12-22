// How a search and a page read look among the steps.

import type { Kind } from '../steps/kinds'
import { explain, text } from '../text'
import type { Looked, Step } from '../types'
import { SourceLine } from './Sources'
import { siteOf } from './sources'

const t = text.web
const of = (s: Step) => s.shown as Looked

const more = (s: Step) => {
  const { sources, problem } = of(s)
  if (problem) return explain(problem).text
  return sources.length > 0 && <ul className="looked">{sources.map((x) => <SourceLine key={x.n} s={x} />)}</ul>
}

export const webSearch: Kind = {
  mood: 'search',
  now: () => t.searching,
  line: (s) => (s.state === 'failed' ? t.failed(of(s).what) : s.state === 'done' ? t.searched(of(s).what, of(s).sources.length) : t.searchingFor(of(s).what)),
  more,
}

/** A number the model gave says nothing to the person until the page is known. */
const site = (s: Step) => (/\./.test(of(s).what) ? siteOf(of(s).what) : '')

export const readPage: Kind = {
  mood: 'search',
  now: () => t.reading,
  line: (s) => (s.state === 'failed' ? t.notRead(site(s)) : s.state === 'done' ? t.read(site(s)) : t.reading),
  more,
}
