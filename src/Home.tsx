import { listed } from './archive/listed'
import { Composer } from './chat/Composer'
import { Picture } from './projects/Picture'
import { projectOf } from './projects/state'
import { recent } from './sidebar/recent'
import { chosenModel } from './chosen'
import { openChat, useApp } from './store'
import { text } from './text'
import type { Chat, Project } from './types'
import { Nano } from './ui/Nano'

/** The project a chat belongs to, or its date when it has none. */
function From({ chat }: { chat: Chat }) {
  const p = useApp((s) => projectOf(s, chat.projectId))
  if (p) return <small className="from-project"><Picture icon={p.icon} colour={p.colour} /><span>{chat.main ? text.threads.main : p.name}</span></small>
  return <small>{new Date(chat.updatedAt).toLocaleDateString('en', { day: 'numeric', month: 'long' })}</small>
}

/** Where a thread of a project starts. */
function NewThread({ project: p }: { project: Project }) {
  return (
    <div className="home">
      <p className="from-project"><Picture icon={p.icon} colour={p.colour} />{p.name}</p>
      <h1>{text.threads.newTitle}</h1>
      <Composer key={p.id} projectId={p.id} placeholder={text.threads.newPlaceholder} />
      <p className="muted">{text.threads.newAbout}</p>
    </div>
  )
}

export function Home() {
  const all = useApp((s) => listed(s).chats)
  const place = useApp((s) => chosenModel(s)?.place)
  const project = useApp((s) => projectOf(s, s.projectId))
  if (project) return <NewThread project={project} />
  const chats = recent(all).slice(0, 3)
  return (
    <>
      <div className="home">
        <Nano mood="idle" size={104} place={place} />
        <h1>{text.home.title[0]}<br />{text.home.title[1]}</h1>
        <Composer placeholder={text.home.placeholder} />
      </div>
      {chats.length > 0 && (
        <section className="recent-cells" aria-label={text.home.recent}>
          {chats.map((c) => (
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
