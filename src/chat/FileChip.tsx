import { useEffect, useState } from 'react'
import { ICONS } from '../panel/Card'
import type { Kind } from '../panel/find'
import { refOf } from '../panel/items'
import { usePanel } from '../panel/state'
import { attempt, openChat, useApp } from '../store'
import { call } from '../host'
import { text } from '../text'
import type { FileInfo } from '../types'
import { Icon, type IconName } from '../ui/Icon'
import { IconButton } from '../ui/parts'

const iconOf = ({ link }: FileInfo): IconName => (link?.chat ? 'speech' : link ? ICONS[link.kind as Kind] : 'file')

export function FileChip({ file, onRemove, onOpen }: { file: FileInfo; onRemove?: () => void; onOpen?: () => void }) {
  const [src, setSrc] = useState<string | null>(null)
  useEffect(() => {
    if (file.kind === 'image') void attempt(call<string>('picture', { id: file.id })).then(setSrc)
  }, [file])
  const words = <><Icon name={iconOf(file)} /><span>{file.name}</span>{file.inside && <small>{text.inside(file.inside)}</small>}</>
  if (onOpen) return <button type="button" className="chip" aria-label={text.links.open(file.name)} title={file.name} onClick={onOpen}>{words}</button>
  return (
    <span className={`chip ${file.kind}`} title={file.name}>
      {src ? <img src={src} alt={file.name} /> : words}
      {onRemove && <IconButton icon="close" size={14} label={text.box.remove(file.name)} onClick={onRemove} />}
    </span>
  )
}

/** A file of a question that was sent. What was linked leads to where it is. */
export function SentChip({ file }: { file: FileInfo }) {
  const { found, go } = usePanel()
  const { creation, chat } = file.link ?? {}
  const there = useApp((s) => !!chat && s.chats.some((c) => c.id === chat))
  const ref = refOf(file.id)
  const open = there ? () => void openChat(chat!) : creation && found.places.has(ref) ? () => go(ref) : undefined
  return <FileChip file={file} onOpen={open} />
}
