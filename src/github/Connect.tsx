import { useEffect, useRef, useState } from 'react'
import { asProblem, call } from '../host'
import { set } from '../store'
import { explain, text } from '../text'
import type { GitHubStatus, RepoOffer } from './types'
import type { Problem } from '../types'
import { Button, Dialog } from '../ui/parts'
import { openLink, useReturning } from './state'
import './github.css'

const t = text.github

export function Wrong({ problem }: { problem: Problem }) {
  const said = explain(problem)
  // the page where the person can solve it
  const page = problem.code === 'github_permission' ? said.detail : null
  return (
    <div className="problem" role="alert">
      <p>{said.text}</p>
      {page ? <div className="actions"><Button onClick={() => openLink(page)}>{t.make.accept}</Button></div> : said.detail && <small>{said.detail}</small>}
    </div>
  )
}

/** A code to type on GitHub. This app never sees the person's password. */
function CodeStep({ onDone, onClose }: { onDone: (s: GitHubStatus) => void; onClose: () => void }) {
  const [code, setCode] = useState<{ code: string; url: string } | null>(null)
  const [opened, setOpened] = useState(false)
  const [problem, setProblem] = useState<Problem | null>(null)
  const here = useRef(true)

  const begin = async () => {
    setProblem(null)
    setCode(null)
    setOpened(false)
    try {
      const code = await call<{ code: string; url: string }>('connect_github')
      if (!here.current) return void call('cancel_github')
      setCode(code)
      const status = await call<GitHubStatus>('wait_github')
      set({ github: status })
      if (here.current) onDone(status)
    } catch (e) {
      const p = asProblem(e)
      if (here.current && p.code !== 'stopped') setProblem(p)
    }
  }
  useEffect(() => {
    here.current = true
    void begin()
    return () => {
      here.current = false
      void call('cancel_github')
    }
  }, [])

  const open = () => {
    void navigator.clipboard.writeText(code!.code)
    setOpened(true)
    openLink(code!.url)
  }
  return (
    <>
      <h2>{t.code.title}</h2>
      {problem ? <Wrong problem={problem} /> : (
        <>
          <p className="muted">{t.code.about}</p>
          <output className="github-code" aria-label={t.code.label}>{code?.code ?? '····-····'}</output>
          <p className="muted" role="status">{!code ? t.code.asking : opened ? t.code.waiting : ' '}</p>
        </>
      )}
      <div className="actions">
        <Button onClick={onClose}>{text.cancel}</Button>
        {problem
          ? <Button kind="main" onClick={() => void begin()}>{t.code.again}</Button>
          : <Button kind="main" disabled={!code} onClick={open}>{t.code.open}</Button>}
      </div>
    </>
  )
}

/** The repositories Prometheus may use. Null until the first look is done. */
export function useRepos(every?: number) {
  const [repos, setRepos] = useState<RepoOffer[] | null>(null)
  const [problem, setProblem] = useState<Problem | null>(null)
  const look = () => void call<RepoOffer[]>('github_repos').then((r) => { setRepos(r); setProblem(null) }, (e) => setProblem(asProblem(e)))
  useReturning(look, [])
  useEffect(() => {
    if (!every) return
    const again = setInterval(look, every)
    return () => clearInterval(again)
  }, [every])
  return { repos, problem }
}

/** Which repositories this app may use is decided on GitHub, so this only shows it. */
function AllowStep({ status, onClose }: { status: GitHubStatus; onClose: () => void }) {
  const [waiting, setWaiting] = useState(false)
  const { repos, problem } = useRepos(waiting ? 4000 : undefined)
  const choose = () => {
    setWaiting(true)
    openLink(status.choose)
  }
  const some = !!repos?.length
  return (
    <>
      <h2>{t.allow.title}</h2>
      <p className="muted">{t.allow.about}</p>
      {problem ? <Wrong problem={problem} /> : (
        <div className="github-allowed" role="status">
          {some ? <ul>{repos.map((r) => <li key={r.name}>{r.name}</li>)}</ul> : <p className="muted">{repos ? t.allow.none : t.allow.looking}</p>}
        </div>
      )}
      <div className="actions">
        <Button kind={some || !repos ? 'soft' : 'main'} onClick={choose}>{some ? t.allow.change : t.allow.choose}</Button>
        <Button kind={some ? 'main' : 'soft'} onClick={onClose}>{t.allow.done}</Button>
      </div>
    </>
  )
}

/** Signs in, then shows what Prometheus may use. With `status` the first part is already done. */
export function ConnectGitHub({ status: first, onClose }: { status?: GitHubStatus; onClose: () => void }) {
  const [status, setStatus] = useState(first ?? null)
  return (
    <Dialog title={status ? t.allow.title : t.code.title} onClose={onClose}>
      {status ? <AllowStep status={status} onClose={onClose} /> : <CodeStep onDone={setStatus} onClose={onClose} />}
    </Dialog>
  )
}
