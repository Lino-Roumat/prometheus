import { useEffect, useState } from 'react'
import { attempt } from '../store'
import { call } from '../host'
import { text } from '../text'
import type { FileInfo } from '../types'
import { Icon } from '../ui/Icon'
import { IconButton } from '../ui/parts'

export function FileChip({ file, onRemove }: { file: FileInfo; onRemove?: () => void }) {
  const [src, setSrc] = useState<string | null>(null)
  useEffect(() => {
    if (file.kind === 'image') void attempt(call<string>('picture', { id: file.id })).then(setSrc)
  }, [file])
  return (
    <span className={`chip ${file.kind}`} title={file.name}>
      {src ? <img src={src} alt={file.name} /> : <><Icon name="file" /><span>{file.name}</span>{file.inside && <small>{text.inside(file.inside)}</small>}</>}
      {onRemove && <IconButton icon="close" size={14} label={text.box.remove(file.name)} onClick={onRemove} />}
    </span>
  )
}
