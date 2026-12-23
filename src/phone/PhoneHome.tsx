import { Composer } from '../chat/Composer'
import { Picture } from '../projects/Picture'
import { projectOf } from '../projects/state'
import { Busy } from '../sidebar/Busy'
import { chosenModel, openChat, useApp } from '../store'
import { text } from '../text'
import type { Chat } from '../types'
import { Icon } from '../ui/Icon'
import { Nano } from '../ui/Nano'

function Recent({ chat }: { chat: Chat }) {
  const project = useApp((s) => projectOf(s, chat.projectId))
  return (
    <button type="button" className="line" onClick={() => void openChat(chat.id)}>
      {project ? <Picture icon={project.icon} colour={project.colour} /> : <Icon name="speech" />}
      <span><b>{chat.title}</b><small>{project?.name ?? text.projects.when(chat.updatedAt)}</small></span>
      <Busy chat={chat.id} />
      <Icon name="right" />
    </button>
  )
}

/** Where a new chat starts, with the last ones above the message box. */
export function PhoneHome() {
  const chats = useApp((s) => s.chats)
  const place = useApp((s) => chosenModel(s)?.place)
  return (
    <>
      <div className="phone-page phone-home">
        <div className="hello"><Nano mood="idle" size={96} place={place} /><h1>{text.home.title[0]}<br />{text.home.title[1]}</h1></div>
        {chats.length > 0 && (
          <section aria-label={text.home.recent}>
            <h2>{text.home.recent}</h2>
            {chats.slice(0, 3).map((c) => <Recent key={c.id} chat={c} />)}
          </section>
        )}
      </div>
      <div className="dock"><Composer placeholder={text.home.placeholder} /></div>
    </>
  )
}
