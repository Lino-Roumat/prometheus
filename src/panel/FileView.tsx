import { useEffect, useState } from 'react'
import { call } from '../host'
import { attempt } from '../store'
import type { FileInfo } from '../types'
import { Words } from './Words'
import { ZipView } from './ZipView'

function Whole({ file }: { file: FileInfo }) {
  const [content, setContent] = useState<string | null>(null)
  useEffect(() => {
    let here = true
    void attempt(call<string>(file.kind === 'image' ? 'picture' : 'file_words', { id: file.id })).then((c) => here && setContent(c))
    return () => {
      here = false
    }
  }, [file.id, file.kind])
  if (content === null) return null
  if (file.kind === 'image') return <div className="panel-picture"><img src={content} alt={file.name} /></div>
  return <Words name={file.name} content={content} />
}

/** A file the person added to a question. */
export function FileView({ file }: { file: FileInfo }) {
  return file.inside ? <ZipView file={file} /> : <Whole file={file} />
}
