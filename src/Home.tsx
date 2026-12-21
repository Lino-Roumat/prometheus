import { Composer } from './chat/Composer'
import { chosenModel, openChat, useApp } from './store'
import { text } from './text'
import { Nano } from './ui/Nano'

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
              <small>{new Date(c.updatedAt).toLocaleDateString('en', { day: 'numeric', month: 'long' })}</small>
              <span>{c.title}</span>
            </button>
          ))}
        </section>
      )}
    </>
  )
}
