import { beforeEach, expect, test, vi } from 'vitest'
import { call } from './host'
import { get, goTo, openChat, refreshChats, refreshOpen, show } from './store'
import type { Chat, OpenChat } from './types'

vi.mock('./host', () => ({ call: vi.fn(), asProblem: (e: unknown) => e }))
const request = vi.mocked(call)
const chat = (id: string): OpenChat => ({ chat: { id } as Chat, messages: [], running: null, versions: [] })

function pending<T>() {
  let reply!: (value: T) => void
  const result = new Promise<T>((resolve) => { reply = resolve })
  return { result, reply }
}

beforeEach(() => {
  request.mockReset()
  goTo('home')
})

test('an update to the old chat cannot cancel opening another chat', async () => {
  show(chat('old'))
  const next = pending<OpenChat>()
  request.mockReturnValueOnce(next.result).mockResolvedValueOnce(chat('old'))
  const opening = openChat('next')
  await refreshOpen('old')
  expect(get().opening).toBe(true)
  next.reply(chat('next'))
  await opening
  expect(get().open?.chat.id).toBe('next')
  expect(get().opening).toBe(false)
})

test('leaving or failing to open a chat releases the message box', async () => {
  const late = pending<OpenChat>()
  request.mockReturnValueOnce(late.result).mockRejectedValueOnce({ code: 'missing' })
  const opening = openChat('late')
  goTo('home')
  expect(get().opening).toBe(false)
  late.reply(chat('late'))
  await opening
  expect(get().view).toBe('home')
  await openChat('missing')
  expect(get().opening).toBe(false)
  expect(get().view).toBe('home')
})

test('overlapping chat lists use the latest request without retrying each other', async () => {
  const old = pending<Chat[]>()
  request.mockReturnValueOnce(old.result).mockResolvedValueOnce([chat('new').chat])
  const first = refreshChats()
  await refreshChats()
  old.reply([chat('old').chat])
  await first
  expect(request).toHaveBeenCalledTimes(2)
  expect(get().chats.map((c) => c.id)).toEqual(['new'])
})
