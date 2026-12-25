import { useEffect, useState, type ReactNode } from 'react'
import { shell } from '../host'
import { attempt } from '../store'
import { text } from '../text'
import { Button, CopyButton, IconButton } from '../ui/parts'
import { titleOf } from './Card'
import { ChangeBar, usePointing } from './ChangeBar'
import type { Item } from './items'
import { fileName } from './page'
import { PageView } from './PageView'

const t = text.panel

function SaveButton({ item, content }: { item: Item; content: string }) {
  const [done, setDone] = useState(false)
  useEffect(() => {
    if (!done) return
    const timer = setTimeout(() => setDone(false), 1500)
    return () => clearTimeout(timer)
  }, [done])
  // false when the person closed the window without saving
  const save = async () => setDone((await attempt(shell<boolean>('save_text', { name: fileName(item, titleOf(item)), text: content }))) === true)
  return <IconButton icon={done ? 'check' : 'save'} label={done ? t.saved : t.save} onClick={() => void save()} />
}

export function Versions({ at, count, go, label = t.versions, older = t.older, newer = t.newer }: { at: number; count: number; go: (n: number) => void; label?: string; older?: string; newer?: string }) {
  if (count < 2) return null
  return (
    <div className="versions" role="group" aria-label={label}>
      <IconButton icon="left" size={16} label={older} disabled={at === 0} onClick={() => go(at - 1)} />
      <span>{t.count(at + 1, count)}</span>
      <IconButton icon="right" size={16} label={newer} disabled={at === count - 1} onClick={() => go(at + 1)} />
    </div>
  )
}

interface View {
  /** What a page may be made of besides itself. */
  items: Item[]
  item: Item
  /** Which of the versions in `item` is shown. */
  version: number
  /** The same for the person, who may choose from more of them. */
  at: number
  count: number
  go: (n: number) => void
  /** It can be changed from here. */
  can: boolean
  /** False for what is only the words of something else, such as a PDF. */
  saves?: boolean
  /** The line on top, with its name and what can be done with it. */
  head: (title: string, buttons: ReactNode) => ReactNode
  /** How a change is going. */
  note?: ReactNode
  /** What is read, when it is nothing that runs. */
  children: ReactNode
}

/** One thing and all that can be done with it: something a model wrote, or a file of the person. */
export function ItemView({ items, item, version, at, count, go, can, saves = true, head, note, children }: View) {
  const v = item.versions[version]!
  const title = titleOf(item)
  const pointing = usePointing(item, v.content)
  return (
    <>
      {head(title, (
        <>
          <Versions at={at} count={count} go={go} />
          {can && <IconButton icon="point" label={pointing.on ? t.point.close : t.point.open} aria-pressed={pointing.on} onClick={() => pointing.turn(!pointing.on)} />}
          <CopyButton value={v.content} label={text.copy} />
          {saves && <SaveButton key={v.ref} item={item} content={v.content} />}
        </>
      ))}
      {at < count - 1 && <div className="panel-note"><span>{t.isOlder}</span><Button onClick={() => go(count - 1)}>{t.toLatest}</Button></div>}
      {v.cut && <div className="panel-note"><span>{t.cutAbout}</span></div>}
      {note}
      {pointing.runs ? <PageView items={items} item={item} version={version} title={title} repairs={at === count - 1 && (can || v.cut || item.changing)} pointing={pointing} /> : <div ref={pointing.box} className="panel-piece">{children}</div>}
      {can && pointing.on && <ChangeBar item={item} title={title} pointing={pointing} />}
    </>
  )
}
