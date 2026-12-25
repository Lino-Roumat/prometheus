import type { Asked, Look } from '../agent/AskCard'
import { field, value } from '../steps/field'
import { text } from '../text'
import type { Step } from '../types'
import { Files, passwords, Words, type One } from './ask'
import './github.css'

const t = text.github.keep
const f = { ...text.github.ask.facts, ...t.facts }

/** The question before a pull request is merged. */
export function lookOfMerging(s: Step, a: Asked): Look {
  const [files, tests] = [(a.files ?? []) as One[], a.tests ?? { all: 0, waiting: 0, failed: [] }]
  const facts: Look['facts'] = [
    [f.repo, t.repo(field(s, 'repo') ?? '', a.private !== false)],
    [f.title, field(s, 'title') ?? ''],
    [f.by, a.by ?? ''],
    [f.tests, t.tests(tests.all, tests.failed, tests.waiting, tests.incomplete)],
  ]
  if (a.blocked) facts.push([f.rules, t.blocked])
  facts.push(...passwords(files))
  if (a.left) facts.push([f.left, t.left(a.left)])
  facts.push([f.undo, t.undoMerge])
  return { icon: 'pull', title: t.merge(value(s, 'number') as number), why: t.mergeWhy(a.into ?? ''), facts, yes: t.yesMerge, no: t.noMerge, below: <Files files={files} more={a.more} /> }
}

/** The question before a new repository, with the project's files or without. */
export function lookOfCreating(s: Step, a: Asked): Look {
  const [repo, closed, files] = [field(s, 'repo') ?? '', a.private !== false, (a.files ?? []) as One[]]
  const facts: Look['facts'] = [[f.repo, repo], [f.seen, closed ? t.onlyYou : t.everyone]]
  if (a.about) facts.push([f.about, <Words text={a.about} />])
  if (a.kept?.length) facts.push([f.kept, text.github.ask.kept(a.kept)])
  facts.push([f.undo, t.undoCreate(closed)])
  return {
    icon: 'plus', title: a.there ? t.fill(repo) : t.create, why: a.there ? t.fillWhy : files.length ? t.sendWhy : t.createWhy, facts,
    yes: a.there ? text.github.ask.send : t.yesCreate, no: a.there ? text.github.ask.no : t.noCreate, below: files.length > 0 && <Files files={files} />,
  }
}

/** The question before a repository is archived or shown to others. */
export function lookOfChanging(s: Step, a: Asked): Look {
  const [repo, stars] = [field(s, 'repo') ?? '', a.stars ?? 0]
  const facts: Look['facts'] = [[f.repo, t.repo(repo, a.private !== false)]]
  switch (field(s, 'change')) {
    case 'archive':
      if (a.ours) facts.push([f.app, t.archiveOurs])
      return { icon: 'box', title: t.archive(repo), why: t.archiveWhy, facts: [...facts, [f.undo, t.undoArchive]], yes: t.yesArchive, no: t.no }
    case 'unarchive':
      return { icon: 'box', title: t.unarchive(repo), why: t.unarchiveWhy, facts: [...facts, [f.undo, t.undoUnarchive]], yes: t.yesUnarchive, no: t.no }
    case 'make_private':
      if (stars) facts.push([f.lost, t.lost(stars)])
      if (a.forks) facts.push([f.copies, t.copies(a.forks)])
      if (a.ours) facts.push([f.app, t.closeOurs])
      return { icon: 'lock', title: t.close(repo), why: t.closeWhy, facts: [...facts, [f.undo, t.undoClose(stars)]], yes: t.yesClose, no: t.no }
    default: {
      const { found, all } = a.passwords ?? { found: [], all: false }
      facts.push([f.passwords, found.length ? t.found(found, all) : t.noneFound(all)], [f.undo, t.undoShow])
      return { icon: 'globe', title: t.show(repo), why: t.showWhy, facts, yes: t.yesShow, no: t.no }
    }
  }
}
