import { expect, test } from 'vitest'
import type { Message, Words } from './types'
import { addWords } from './words'

const m = { body: 'Hé', thinking: '' } as Message
const w = (bodyAt: number, body: string) => ({ bodyAt, body, thinkingAt: 0, thinking: '', thinkingMs: null }) as unknown as Words

test('new words go at the end', () => expect(addWords(m, w(2, 'llo'))?.body).toBe('Héllo'))
test('words already there are not doubled', () => {
  expect(addWords(m, w(0, 'Hé'))?.body).toBe('Hé')
  expect(addWords(m, w(1, 'éllo'))?.body).toBe('Héllo')
})
test('a gap asks for the chat again', () => expect(addWords(m, w(5, 'x'))).toBeNull())
