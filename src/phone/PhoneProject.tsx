import { useState } from 'react'
import { ChatPage } from '../chat/ChatPage'
import { Composer } from '../chat/Composer'
import { Panel } from '../panel/Panel'
import { ProjectAbout, ProjectName } from '../projects/ProjectPage'
import { projectOf } from '../projects/state'
import { mainOf, useApp } from '../store'
import { text } from '../text'
import { ProjectLead, Threads } from '../threads/Threads'
import { IconButton } from '../ui/parts'
import type { Project } from '../types'
import { useBack } from './back'

const t = text.threads

/** What the PC shows beside the main chat of a project has a page of its own here. */
function About({ project: p, onClose }: { project: Project; onClose: () => void }) {
  useBack(true, onClose)
  return (
    <>
      <header className="topbar own">
        <IconButton icon="back" size={22} label={text.phone.back} onClick={onClose} />
        <div className="bar-title"><span>{p.name}</span><h1>{t.lead}</h1></div>
      </header>
      <div className="phone-page project-body"><aside className="about" aria-label={text.projects.side}><Threads project={p} /><ProjectAbout project={p} /></aside></div>
    </>
  )
}

/** One project: its main chat, with its threads and what the models know about it one tap away. */
export function PhoneProject() {
  const p = useApp((s) => projectOf(s, s.projectId))
  const begun = useApp((s) => !!mainOf(s, s.projectId))
  const open = useApp((s) => !!s.open)
  const [about, setAbout] = useState(false)
  if (!p) return null
  if (about) return <About project={p} onClose={() => setAbout(false)} />
  const lead = <ProjectLead project={p} onClick={() => setAbout(true)} />
  if (begun || open) return <div className="beside"><div className="talk">{lead}{open && <ChatPage />}</div><Panel /></div>
  return (
    <>
      <div className="phone-page">
        <ProjectName project={p} />
        {lead}
        <p className="muted main-about">{t.mainAbout}</p>
      </div>
      <div className="dock"><Composer key={p.id} projectId={p.id} main placeholder={t.mainPlaceholder} /></div>
    </>
  )
}
