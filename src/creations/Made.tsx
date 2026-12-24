import { useState } from 'react'
import { text } from '../text'
import type { Project } from '../types'
import { Cell } from './Cell'
import { useHiding } from './hiding'
import { useCreations } from './state'

const t = text.creations
/** More than this, and the rest of the page would be far away. */
const SHORT = 6

/** What was made in the conversations of a project. */
export function Made({ project }: { project: Project }) {
  const { all, mark } = useCreations(project.id)
  const [whole, setWhole] = useState(false)
  const { markOf, note } = useHiding(mark)
  if (!all.length && !note) return null
  const shown = whole ? all : all.slice(0, SHORT)
  return (
    <section className="creations made" aria-label={t.title}>
      <div className="aside-title"><h2>{t.title}</h2></div>
      <ul>{shown.map((c) => <Cell key={c.item.id} c={c} project={project.id} onMark={markOf(c)} />)}</ul>
      {shown.length < all.length && <button type="button" className="quiet" onClick={() => setWhole(true)}>{text.threads.all(all.length)}</button>}
      {note}
    </section>
  )
}
