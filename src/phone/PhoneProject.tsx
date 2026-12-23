import { useState } from 'react'
import { Composer } from '../chat/Composer'
import { ProjectAbout, ProjectChats, ProjectName } from '../projects/ProjectPage'
import { projectOf } from '../projects/state'
import { useApp } from '../store'
import { text } from '../text'
import { Icon } from '../ui/Icon'
import { IconButton } from '../ui/parts'
import type { Project } from '../types'
import { useBack } from './back'

const t = text.phone.project

/** What the PC shows beside the chats of a project has a page of its own here. */
function About({ project: p, onClose }: { project: Project; onClose: () => void }) {
  useBack(true, onClose)
  return (
    <>
      <header className="topbar own">
        <IconButton icon="back" size={22} label={text.phone.back} onClick={onClose} />
        <div className="bar-title"><span>{p.name}</span><h1>{t.title}</h1></div>
      </header>
      <div className="phone-page project-body"><ProjectAbout project={p} /></div>
    </>
  )
}

/** One project: its chats first, and what the models know about it one tap away. */
export function PhoneProject() {
  const p = useApp((s) => projectOf(s, s.projectId))
  const [about, setAbout] = useState(false)
  if (!p) return null
  if (about) return <About project={p} onClose={() => setAbout(false)} />
  return (
    <>
      <div className="phone-page">
        <ProjectName project={p} />
        <button type="button" className="line" onClick={() => setAbout(true)}>
          <Icon name="file" size={22} /><span><b>{t.title}</b><small>{t.about}</small></span><Icon name="right" />
        </button>
        <ProjectChats project={p} />
      </div>
      <div className="dock"><Composer key={p.id} projectId={p.id} placeholder={text.projects.ask} /></div>
    </>
  )
}
