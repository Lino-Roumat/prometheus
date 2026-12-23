import { expect, test } from 'vitest'
import type { Asked } from '../agent/AskCard'
import type { Step } from '../types'
import { lookOfSending } from './ask'

test('a password file that is taken out is no reason to feel safe', () => {
  const file = (path: string, kind: string, secret: boolean) => ({ path, kind, secret, added: 0, removed: 0 })
  const passwords = (...files: object[]) =>
    lookOfSending({ shown: { title: 'Out', repo: 'lino/boat' } } as unknown as Step, { what: 'pull_request', files } as unknown as Asked).facts.filter(([name]) => name === 'Passwords').map(([, words]) => words)
  expect(passwords(file('a.txt', 'deleted', false))).toEqual([])
  expect(passwords(file('.env', 'deleted', true))).toEqual(['.env will be removed, but older versions on GitHub still show what was in it. Change those passwords'])
})
