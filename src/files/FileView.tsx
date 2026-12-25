import { useEffect, useMemo, useState, type ReactNode } from 'react'
import { call } from '../host'
import type { Item } from '../panel/items'
import { ItemView } from '../panel/ItemView'
import { Words } from '../panel/Words'
import { ZipView } from '../panel/ZipView'
import { attempt } from '../store'
import type { FileInfo } from '../types'
import { isWhole, itemOf, partsOf } from './item'

const read = (file: FileInfo, version?: number) => attempt(call<string>(file.kind === 'image' ? 'picture' : 'file_words', { id: file.id, version }))

/** What is in a file now, or was in an older version. Null until it is there. After a change the old words stay until
 *  the new ones come. */
function useContent(file: FileInfo, version: number | null): string | null {
  const [has, setHas] = useState<{ of: string; content: string } | null>(null)
  const of = `${file.id} ${version ?? 'now'}`
  useEffect(() => {
    let here = true
    void read(file, version ?? undefined).then((content) => here && content !== null && setHas({ of, content }))
    return () => {
      here = false
    }
  }, [of, file.changedAt])
  return has?.of === of ? has.content : null
}

const NONE: Item[] = []
/** The files a page is made of besides itself. Null until all of them are there. */
function useParts(parts: FileInfo[]): Item[] | null {
  const [has, setHas] = useState<{ of: string; items: Item[] } | null>(null)
  const of = parts.map((f) => `${f.id} ${f.changedAt ?? ''}`).join()
  useEffect(() => {
    let here = true
    if (of) void Promise.all(parts.map(async (f) => itemOf(f, (await read(f)) ?? ''))).then((items) => here && setHas({ of, items }))
    return () => {
      here = false
    }
  }, [of])
  return of ? (has?.of === of ? has.items : null) : NONE
}

interface View {
  file: FileInfo
  /** The files beside it, which a page may be made of. */
  all: FileInfo[]
  /** It can be changed from here. */
  can: boolean
  head: (title: string, buttons?: ReactNode) => ReactNode
  note?: ReactNode
}

function Read({ file, all, can, head, note }: View) {
  const last = file.versions ?? 0
  // null for the latest, also when a newer one comes
  const [older, setOlder] = useState<number | null>(null)
  const at = older !== null && older < last ? older : last
  const content = useContent(file, at < last ? at : null)
  const item = useMemo(() => (content === null ? null : itemOf(file, content)), [file.id, file.name, content])
  const items = useParts(useMemo(() => (content === null ? [] : partsOf(file, content, all)), [file.id, content, all]))
  if (!item || !items) return head(file.name)
  return (
    <ItemView items={items} item={item} version={0} at={at} count={last + 1} go={(n) => setOlder(n < last ? n : null)} can={can && at === last} saves={isWhole(file)} head={head} note={note}>
      <Words name={file.name} content={item.versions[0]!.content} />
    </ItemView>
  )
}

function Picture({ file, head }: View) {
  const content = useContent(file, null)
  return <>{head(file.name)}{content && <div className="panel-picture"><img src={content} alt={file.name} /></div>}</>
}

/** A file of a project, or one the person added to a question, shown the way its kind is best seen. */
export function FileView(all: View) {
  if (all.file.inside) return <>{all.head(all.file.name)}<ZipView file={all.file} /></>
  return all.file.kind === 'image' ? <Picture {...all} /> : <Read {...all} />
}
