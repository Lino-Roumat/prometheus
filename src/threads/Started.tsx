import { call } from '../host'
import { canOpenBeside, openBeside } from '../split/state'
import { attempt, openChat, useApp } from '../store'
import { text } from '../text'
import type { Brought, Message } from '../types'
import { Icon } from '../ui/Icon'
import { Button, IconButton } from '../ui/parts'
import { standOf } from './order'
import { givenIn, type GivenThread } from './ThreadsCard'
import { StandNote } from './Threads'
import './threads.css'

const t = text.threads

function Line({ thread }: { thread: GivenThread }) {
  const chat = useApp((s) => s.chats.find((c) => c.id === thread.chat))
  const stand = useApp((s) => chat && standOf(s, chat))
  const beside = useApp((s) => !!chat && canOpenBeside(s, chat))
  // it was deleted since
  if (!chat) return null
  return (
    <div className="started-line">
      <button type="button" onClick={() => void openChat(chat.id)}>
        <span>{chat.title}</span>
        {stand && <StandNote stand={stand} />}
        <Icon name="right" size={16} />
      </button>
      {beside && <IconButton icon="beside" size={16} label={text.split.openOne(chat.title)} onClick={() => void openBeside(chat.id)} />}
    </div>
  )
}

/** The threads an answer started, how far each one is, and the way there. */
export function Started({ m }: { m: Message }) {
  const all = m.steps.filter((s) => s.tool === 'start_threads' && s.state === 'done').flatMap(givenIn).filter((x) => x.chat)
  const stands = useApp((s) => all.map((x) => s.chats.find((c) => c.id === x.chat)).map((c) => (c ? standOf(s, c) : '')).join())
  if (!all.length || !stands.replaceAll(',', '')) return null
  const some = (...wanted: string[]) => stands.split(',').some((s) => wanted.includes(s))
  return (
    <section className="started" aria-label={t.started}>
      {all.map((x) => <Line key={x.chat} thread={x} />)}
      {some('asks', 'working', 'waiting')
        ? <div className="started-all"><Button onClick={() => void attempt(call('stop_threads', { id: m.chatId }))}>{t.stopAll}</Button></div>
        : some('stopped', 'failed') && <div className="started-all"><Button onClick={() => void attempt(call('resume_threads', { id: m.chatId }))}>{t.goOn}</Button></div>}
    </section>
  )
}

/** The threads whose results came with a question. */
export function Back({ brings }: { brings: Brought[] }) {
  const chats = useApp((s) => s.chats)
  if (!brings.length) return null
  return (
    <div className="back-from" role="group" aria-label={t.back}>
      <span className="muted">{t.back}</span>
      {brings.map((b) => {
        const name = b.answer ? b.name : t.notDone(b.name)
        return chats.some((c) => c.id === b.thread)
          ? <button key={b.thread} type="button" className="chip" data-done={!!b.answer} onClick={() => void openChat(b.thread)}>{b.answer && <Icon name="check" size={16} />}<span>{name}</span></button>
          : <span key={b.thread} className="chip" data-done={!!b.answer}><span>{name}</span></span>
      })}
    </div>
  )
}

/** Where a branch leaves the chat it comes from. */
export function Branched({ from }: { from: string | null }) {
  const chat = useApp((s) => s.chats.find((c) => c.id === from))
  if (!chat) return null
  return (
    <div className="branched" role="note">
      <Icon name="branch" size={16} />
      <p>{t.branched} <button type="button" onClick={() => void openChat(chat.id)}>{chat.title}</button>. <span>{t.branchedAbout}</span></p>
    </div>
  )
}
