import { useEffect, useState } from 'react'
import { Markdown } from '../chat/Markdown'
import { call } from '../host'
import { attempt } from '../store'
import { text } from '../text'
import type { FileInfo } from '../types'
import { CodeView } from './CodeView'

const ends = (name: string) => /\.([a-z0-9]+)$/i.exec(name)?.[1]?.toLowerCase() ?? ''

/** A file the person added to a question. */
export function FileView({ file }: { file: FileInfo }) {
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
  const end = ends(file.name)
  if (/^(md|markdown)$/.test(end)) return <div className="panel-document" tabIndex={0}><Markdown text={content} /></div>
  if (/^(pdf|txt|)$/.test(end)) {
    return (
      <>
        {end === 'pdf' && <div className="panel-note"><span>{text.panel.fromPdf}</span></div>}
        <pre className="panel-words" tabIndex={0}>{content}</pre>
      </>
    )
  }
  return <CodeView code={content} language={end} file={file.name} live={false} />
}
