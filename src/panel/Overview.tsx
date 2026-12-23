import { useState, type ReactNode } from 'react'
import { talk } from '../chat/talk'
import { shell } from '../host'
import { projectOf } from '../projects/state'
import { Picture } from '../projects/Picture'
import { attempt, openProject, useApp } from '../store'
import { text } from '../text'
import { Icon } from '../ui/Icon'
import { siteOf } from '../web/sources'
import { useKnownSources } from '../web/state'
import { ICONS, titleOf } from './Card'
import { kindOf } from './contents'
import { useContents, usePanel } from './state'

const t = text.panel
/** More than this and what comes below would be hard to find. */
const FEW = 6

function Row({ icon, name, about, hint, onClick }: { icon?: ReactNode; name: string; about?: string; hint?: string; onClick: () => void }) {
  return (
    <button type="button" className="panel-row" title={hint ?? name} onClick={onClick}>
      {icon}
      <span><b>{name}</b>{about && <small>{about}</small>}</span>
    </button>
  )
}

function Group({ title, rows, every }: { title: string; rows: ReactNode[]; every?: boolean }) {
  const [all, setAll] = useState(false)
  if (!rows.length) return null
  const shown = all || every || rows.length <= FEW + 1 ? rows : rows.slice(0, FEW)
  return (
    <section aria-label={title}>
      <h3>{title}</h3>
      {shown}
      {shown.length < rows.length && <button type="button" className="quiet" onClick={() => setAll(true)}>{t.showAll(rows.length)}</button>}
    </section>
  )
}

/** Everything in the chat, to find it again. */
export function Overview({ hidesChat }: { hidesChat: () => boolean }) {
  const { found, show, go, toggle } = usePanel()
  const { questions, files, changed } = useContents()
  const sources = useKnownSources()
  const project = useApp((s) => projectOf(s, s.open?.chat.projectId))
  const items = [...found.items].sort((a, b) => b.versions.at(-1)!.at - a.versions.at(-1)!.at)

  const toQuestion = (id: string) => {
    // in a small window the panel lies over the chat
    if (hidesChat()) toggle()
    requestAnimationFrame(() => talk.toMessage(id))
  }
  return (
    <div className="panel-all" tabIndex={-1}>
      <Group title={t.made} rows={items.map((i) => {
        const last = i.versions.at(-1)!
        const about = last.live ? t.writing(t.kinds[i.kind]) : t.versionsOf(t.kinds[i.kind], i.versions.length)
        return <Row key={i.versions[0]!.ref} icon={<Icon name={ICONS[i.kind]} />} name={titleOf(i)} about={about} onClick={() => go(last.ref)} />
      })} />
      <Group title={t.changed} rows={changed.map((f) => (
        <Row key={f.path} icon={<Icon name="pen" />} name={f.path.split('/').pop()!} hint={f.path} about={t.times(text.agent.changes.kinds[kindOf(f)], f.times.length)} onClick={() => show({ is: 'change', path: f.path })} />
      ))} />
      <Group title={t.files} rows={files.map((f) => (
        <Row key={f.id} icon={<Icon name={f.kind === 'image' ? 'image' : 'file'} />} name={f.name} onClick={() => show({ is: 'file', id: f.id })} />
      ))} />
      <Group title={t.web} rows={sources.map((s) => (
        <Row key={s.n} icon={<Icon name="globe" />} name={s.title} about={siteOf(s.url)} hint={s.url} onClick={() => void attempt(shell('open_link', { url: s.url }))} />
      ))} />
      {project && <Group title={t.project} rows={[<Row key={project.id} icon={<Picture icon={project.icon} colour={project.colour} />} name={project.name} onClick={() => openProject(project.id)} />]} />}
      <Group every title={t.questions} rows={questions.map((q) => (
        <Row key={q.id} name={q.body.trim().split('\n')[0] || q.files.map((f) => f.name).join(', ')} onClick={() => toQuestion(q.id)} />
      ))} />
    </div>
  )
}
