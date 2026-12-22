import { Composer } from './chat/Composer'
import { Picture } from './projects/Picture'
import { projectOf } from './projects/state'
import { chosenModel, openChat, useApp } from './store'
import { text } from './text'
import type { Chat } from './types'
import { Nano } from './ui/Nano'

/** The project a chat belongs to, or its date when it has none. */
function From({ chat }: { chat: Chat }) {
  const p = useApp((s) => projectOf(s, chat.projectId))
  if (p) return <small className="from-project"><Picture icon={p.icon} colour={p.colour} /><span>{p.name}</span></small>
  return <small>{new Date(chat.updatedAt).toLocaleDateString('en', { day: 'numeric', month: 'long' })}</small>
}

export function Home() {
  const chats = useApp((s) => s.chats)
  const place = useApp((s) => chosenModel(s)?.place)
  return (
    <>
      <div className="home">
        <Nano mood="idle" size={104} place={place} />
        <h1>{text.home.title[0]}<br />{text.home.title[1]}</h1>
        <Composer placeholder={text.home.placeholder} />
      </div>
      {chats.length > 0 && (
        <section className="recent-cells" aria-label={text.home.recent}>
          {chats.slice(0, 3).map((c) => (
            <button key={c.id} type="button" onClick={() => void openChat(c.id)}>
              <From chat={c} />
              <span>{c.title}</span>
            </button>
          ))}
        </section>
      )}
    </>
  )
}
