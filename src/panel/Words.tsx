import { Markdown } from '../chat/Markdown'
import { text } from '../text'
import { CodeView } from './CodeView'

const ends = (name: string) => /\.([a-z0-9]+)$/i.exec(name)?.[1]?.toLowerCase() ?? ''

/** The words of a file, shown the way its kind is best read. */
export function Words({ name, content }: { name: string; content: string }) {
  const end = ends(name)
  if (/^(md|markdown)$/.test(end)) return <div className="panel-document" tabIndex={0}><Markdown text={content} /></div>
  if (/^(pdf|txt|)$/.test(end)) {
    return (
      <>
        {end === 'pdf' && <div className="panel-note"><span>{text.panel.fromPdf}</span></div>}
        <pre className="panel-words" tabIndex={0}>{content}</pre>
      </>
    )
  }
  return <CodeView code={content} language={end} file={name} live={false} />
}
