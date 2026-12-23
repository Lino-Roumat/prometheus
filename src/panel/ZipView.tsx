import { useEffect, useState } from 'react'
import { call } from '../host'
import { attempt } from '../store'
import { text } from '../text'
import type { FileInfo, ZipFiles } from '../types'
import { Icon } from '../ui/Icon'
import { Button } from '../ui/parts'
import { Group, Row } from './rows'
import { Words } from './Words'

const t = text.panel.zip
const nameOf = (path: string) => path.split('/').pop()!
const folderOf = (path: string) => path.split('/').slice(0, -1).join('/')

/** The files a model reads from a zip, and those it can't. */
export function ZipView({ file }: { file: FileInfo }) {
  const [zip, setZip] = useState<ZipFiles | null>(null)
  const [open, setOpen] = useState<number | null>(null)
  useEffect(() => {
    let here = true
    void attempt(call<ZipFiles>('zip_files', { id: file.id })).then((z) => here && setZip(z))
    return () => {
      here = false
    }
  }, [file.id])
  if (!zip) return null
  const one = open === null ? undefined : zip.files[open]
  if (one) {
    return (
      <>
        <div className="panel-note"><span className="path">{one.name}</span><Button onClick={() => setOpen(null)}>{t.back}</Button></div>
        <Words key={one.name} name={one.name} content={one.text} />
      </>
    )
  }
  const names = (all: string[]) => all.map((name) => <p key={name} className="panel-row muted" title={name}>{name}</p>)
  return (
    <>
      <div className="panel-note"><span>{t.about}</span></div>
      <div className="panel-all" tabIndex={-1}>
        <Group every title={t.read} rows={zip.files.map((f, n) => (
          <Row key={n} icon={<Icon name="file" />} name={nameOf(f.name)} about={folderOf(f.name)} hint={f.name} onClick={() => setOpen(n)} />
        ))} />
        <Group title={t.secret} rows={names(zip.secret)} />
        <Group title={t.left} rows={names(zip.left)} />
      </div>
    </>
  )
}
