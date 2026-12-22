// How a search and a page read look among the steps.

import type { Kind } from '../steps/field'
import { explain, text } from '../text'
import type { Step } from '../types'
import { SourceLine } from './SourceList'
import { lookedIn as of, siteOf } from './sources'

const t = text.web

const more = (s: Step) => {
  const { sources, problem } = of(s)
  if (problem) return explain(problem).text
  return sources.length > 0 && <ul className="looked">{sources.map((x) => <SourceLine key={x.n} s={x} />)}</ul>
}

export const webSearch: Kind = {
  mood: 'search',
  now: () => t.searching,
  doing: (s) => t.searchingFor(of(s).what),
  line: (s) => (s.state === 'failed' ? t.failed(of(s).what) : t.searched(of(s).what, of(s).sources.length)),
  more,
}

/** A number the model gave says nothing to the person until the page is known. */
const site = (s: Step) => (/\./.test(of(s).what) ? siteOf(of(s).what) : '')

export const readPage: Kind = {
  mood: 'search',
  now: () => t.reading,
  line: (s) => (s.state === 'failed' ? t.notRead(site(s)) : t.read(site(s))),
  more,
}
