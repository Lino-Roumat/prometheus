import { useEffect, useState, type ReactNode } from 'react'
import { asProblem, call } from '../host'
import { put } from '../projects/state'
import { onPhone } from '../phone/on'
import { attempt, useApp } from '../store'
import { explain, text } from '../text'
import type { GitHubStatus, RepoState } from './types'
import type { Problem, Project, Repo } from '../types'
import { Icon } from '../ui/Icon'
import { Button, IconButton, OnPc, Popover } from '../ui/parts'
import { ConnectGitHub } from './Connect'
import { NewRepo } from './NewRepo'
import { PickRepo } from './PickRepo'
import { openLink, useGitHub, useReturning } from './state'

const t = text.github.project

/** How the folder stands. Looked at again when an answer that may have changed it has ended. */
function useRepoState(p: Project) {
  const [state, setState] = useState<RepoState | null>(null)
  const [problem, setProblem] = useState<Problem | null>(null)
  const working = useApp((s) => s.chats.some((c) => c.projectId === p.id && s.busy.includes(c.id)))
  const look = () => {
    if (!p.folder) return setState(null)
    void call<RepoState>('repo_state', { id: p.id }).then((s) => { setState(s); setProblem(null) }, (e) => setProblem(asProblem(e)))
  }
  useReturning(look, [p.id, p.folder, p.repo, working])
  return { state, problem, working }
}

function place(r: Repo, s: RepoState) {
  if (r.pull && r.pull.branch === s.branch) return t.pull(r.pull.number, r.pull.title)
  return !s.branch ? t.old : s.branch === r.main ? t.main : t.branch(s.branch)
}

const Title = ({ children }: { children?: ReactNode }) => <div className="aside-title"><h2>{t.title}</h2>{children}</div>

function Linked({ project: p, repo: r, status, onPick }: { project: Project; repo: Repo; status: GitHubStatus; onPick: () => void }) {
  const { state, problem, working } = useRepoState(p)
  const [getting, setGetting] = useState(false)
  const [brought, setBrought] = useState<number | null>(null)
  // what was brought is old news once a model worked on it
  useEffect(() => setBrought(null), [working])
  const pull = r.pull && r.pull.branch === state?.branch ? r.pull : null
  const url = `${status.web}/${r.name}`
  const latest = async () => {
    setGetting(true)
    setBrought(null)
    const now = await attempt(call<{ project: Project; files: number }>('latest_repo', { id: p.id }))
    if (now) {
      put(now.project)
      setBrought(now.files)
    }
    setGetting(false)
  }
  const leave = async () => {
    const now = await attempt(call<Project>('leave_repo', { id: p.id }))
    if (now) put(now)
  }
  return (
    <>
      <Title>
        <Popover title={r.name} className="folder-menu below" button={(b) => <IconButton icon="more" label={t.more} {...b} />}>
          {(close) => (
            <>
              <button type="button" className="item" onClick={() => { close(); openLink(pull ? `${url}/pull/${pull.number}` : url) }}><Icon name="web" size={16} />{t.open}</button>
              {!onPhone && <button type="button" className="item" onClick={() => { close(); onPick() }}><Icon name="pen" size={16} />{t.change}</button>}
              <button type="button" className="item danger" onClick={() => { close(); void leave() }}><Icon name="close" size={16} />{t.leave}</button>
            </>
          )}
        </Popover>
      </Title>
      <button type="button" className="link" title={t.open} onClick={() => openLink(url)}>{r.name}</button>
      {problem && <p className="muted">{explain(problem).text}</p>}
      {r.archived && <p>{t.archived}</p>}
      {state && !problem && <p>{place(r, state)}</p>}
      {state && !problem && <p className="muted" role="status">{brought === null ? t.unsent(state.changed ?? 0, state.unsent ?? 0) : t.brought(brought)}</p>}
      <Button disabled={getting || working || !!problem} onClick={() => void latest()}>{getting ? t.getting : t.latest}</Button>
    </>
  )
}

function Unlinked({ project: p, onPick, onMake }: { project: Project; onPick: () => void; onMake: () => void }) {
  const { state } = useRepoState(p)
  const found = p.folder && state?.found
  const use = async () => {
    const now = await attempt(call<Project>('link_repo', { id: p.id, repo: found }))
    if (now) put(now)
  }
  return (
    <>
      <Title />
      <p className="muted">{found ? t.found(found) : p.folder ? t.noneYet : t.none}</p>
      {found && <Button onClick={() => void use()}>{t.use}</Button>}
      {onPhone ? <OnPc>{text.phone.project.download}</OnPc> : (
        <div className="repository-ways">
          {!found && <Button onClick={onMake}>{t.make}</Button>}
          <Button onClick={onPick}>{found ? t.change : t.choose}</Button>
        </div>
      )}
    </>
  )
}

/** The repository a project works on. */
export function Repository({ project: p }: { project: Project }) {
  const status = useGitHub()
  const download = useApp((s) => s.downloads[p.id])
  const [open, setOpen] = useState<'connect' | 'pick' | 'make' | null>(null)
  if (!status) return null
  const pick = () => setOpen('pick')
  const inside = () => {
    if (download && download.percent !== null) {
      return (
        <>
          <Title />
          <p role="status">{t.downloading(download.repo, download.percent)}</p>
          <progress max={100} value={download.percent} aria-label={t.downloading(download.repo, download.percent)} />
          <Button onClick={() => void attempt(call('stop_download', { id: p.id }))}>{t.stop}</Button>
        </>
      )
    }
    if (!status.login) return <><Title /><p className="muted">{p.repo ? t.lost : t.off}</p><Button onClick={() => setOpen('connect')}>{text.github.connect}</Button></>
    return p.repo ? <Linked project={p} repo={p.repo} status={status} onPick={pick} /> : <Unlinked project={p} onPick={pick} onMake={() => setOpen('make')} />
  }
  return (
    <section aria-label={t.title} className="repository">
      {inside()}
      {open === 'connect' && <ConnectGitHub onClose={() => setOpen(null)} />}
      {open === 'make' && <NewRepo project={p} onClose={() => setOpen(null)} />}
      {open === 'pick' && <PickRepo project={p} status={status} onClose={() => setOpen(null)} />}
    </section>
  )
}
