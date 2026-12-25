import { listed } from '../archive/listed'
import { Composer } from '../chat/Composer'
import { Picture } from '../projects/Picture'
import { projectOf } from '../projects/state'
import { Busy } from '../sidebar/Busy'
import { recent } from '../sidebar/recent'
import { chosenModel } from '../chosen'
import { openChat, useApp } from '../store'
import { text } from '../text'
import type { Chat } from '../types'
import { Icon } from '../ui/Icon'
import { Nano } from '../ui/Nano'
import { VersionLine } from '../updates/VersionLine'

function Recent({ chat }: { chat: Chat }) {
  const project = useApp((s) => projectOf(s, chat.projectId))
  return (
    <button type="button" className="line" onClick={() => void openChat(chat.id)}>
      {project ? <Picture icon={project.icon} colour={project.colour} /> : <Icon name="speech" />}
      <span><b>{chat.title}</b><small>{(chat.main ? text.threads.main : project?.name) ?? text.projects.when(chat.updatedAt)}</small></span>
      <Busy chat={chat.id} />
      <Icon name="right" />
    </button>
  )
}

/** Where a new chat starts, with the last ones above the message box. */
export function PhoneHome() {
  const all = useApp((s) => listed(s).chats)
  const place = useApp((s) => chosenModel(s)?.place)
  const project = useApp((s) => projectOf(s, s.projectId))
  const update = useApp((s) => s.update)
  if (project) {
    return (
      <>
        <div className="phone-page phone-home"><div className="hello"><h1>{text.threads.newTitle}</h1><p className="muted">{text.threads.newAbout}</p></div></div>
        <div className="dock"><Composer key={project.id} projectId={project.id} placeholder={text.threads.newPlaceholder} /></div>
      </>
    )
  }
  const chats = recent(all).slice(0, 3)
  return (
    <>
      <div className="phone-page phone-home">
        <div className="hello"><Nano mood="idle" size={96} place={place} /><h1>{text.home.title[0]}<br />{text.home.title[1]}</h1></div>
        {update.state === 'ready' && <VersionLine version={update.version} />}
        {chats.length > 0 && (
          <section aria-label={text.home.recent}>
            <h2>{text.home.recent}</h2>
            {chats.map((c) => <Recent key={c.id} chat={c} />)}
          </section>
        )}
      </div>
      <div className="dock"><Composer placeholder={text.home.placeholder} /></div>
    </>
  )
}
