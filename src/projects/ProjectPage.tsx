import { AwayProject } from '../archive/AwayBar'
import { Composer } from '../chat/Composer'
import { Made } from '../creations/Made'
import { FilePage } from '../files/FilePage'
import { onPhone } from '../phone/on'
import { Apps } from '../play/Apps'
import { openChat, set, useApp } from '../store'
import { text } from '../text'
import { StandNote, Threads } from '../threads/Threads'
import type { Project } from '../types'
import { Icon } from '../ui/Icon'
import { ProjectAbout } from './About'
import { LookButton } from './Picture'
import { ProjectMenu } from './ProjectMenu'
import { mainOf, projectOf, saveProject } from './state'

export function ProjectName({ project: p }: { project: Project }) {
  return (
    <div className="project-name">
      <LookButton look={p} onPick={(l) => void saveProject(p.id, l)} />
      <div><h1>{p.name}</h1>{p.about && <p className="muted">{p.about}</p>}</div>
      {!onPhone && <ProjectMenu project={p} />}
    </div>
  )
}

/** Where the main chat is asked something, from the page of its project. */
export function MainBox({ project: p }: { project: Project }) {
  const main = useApp((s) => mainOf(s, p.id))
  const asks = useApp((s) => s.asking.some((q) => q.chat === main?.id))
  // what it asks can only be read there
  if (main && asks) {
    return (
      <button type="button" className="main-needs" onClick={() => void openChat(main.id)}>
        <Icon name="speech" /><span>{text.threads.mainNeeds}</span><StandNote stand="asks" /><Icon name="right" size={16} />
      </button>
    )
  }
  return <Composer key={main?.id ?? p.id} chatId={main?.id} projectId={p.id} main={!main} placeholder={main ? text.threads.mainAsk : text.threads.mainPlaceholder} />
}

/** Everything in one project: its conversations, what was made in them, and what the models know about it. */
export function ProjectPage() {
  const p = useApp((s) => projectOf(s, s.projectId))
  const begun = useApp((s) => !!mainOf(s, s.projectId))
  const file = useApp((s) => p?.files.find((f) => f.id === s.fileId))
  if (!p) return null
  if (file) return <FilePage project={p} file={file} />
  return (
    <div className="project">
      <AwayProject project={p} />
      <div className="project-page">
        <ProjectName project={p} />
        <div className="project-ask">
          <MainBox project={p} />
          {!begun && <p className="muted">{text.threads.mainAbout}</p>}
        </div>
        <div className="project-parts">
          <div><Threads key={p.id} project={p} /><Apps key={`apps:${p.id}`} project={p} /><Made key={`made:${p.id}`} project={p} /></div>
          <aside className="about" aria-label={text.projects.side}><ProjectAbout key={p.id} project={p} onOpen={(id) => set({ fileId: id })} /></aside>
        </div>
      </div>
    </div>
  )
}
