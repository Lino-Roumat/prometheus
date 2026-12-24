import { AwayProject } from '../archive/AwayBar'
import { Made } from '../creations/Made'
import { Apps } from '../play/Apps'
import { ProjectAbout } from '../projects/About'
import { MainBox, ProjectName } from '../projects/ProjectPage'
import { projectOf } from '../projects/state'
import { mainOf, useApp } from '../store'
import { text } from '../text'
import { Threads } from '../threads/Threads'

/** One project: everything in it on one page, with the message box of its main chat at the bottom. */
export function PhoneProject() {
  const p = useApp((s) => projectOf(s, s.projectId))
  const begun = useApp((s) => !!mainOf(s, s.projectId))
  if (!p) return null
  return (
    <>
      <AwayProject project={p} />
      <div className="phone-page phone-project" key={p.id}>
        <ProjectName project={p} />
        {!begun && <p className="muted main-about">{text.threads.mainAbout}</p>}
        <Threads project={p} />
        <Apps project={p} />
        <Made project={p} />
        <aside className="about" aria-label={text.projects.side}><ProjectAbout project={p} /></aside>
      </div>
      <div className="dock"><MainBox project={p} /></div>
    </>
  )
}
