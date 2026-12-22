import { useLayoutEffect, useMemo, useRef } from 'react'
import { paint } from '../chat/CodeBox'

export function CodeView({ code, language, file, live }: { code: string; language: string; file?: string; live: boolean }) {
  const box = useRef<HTMLDivElement>(null)
  const follow = useRef(true)
  const coloured = useMemo(() => paint(code, language, file), [code, language, file])
  const numbers = useMemo(() => code.split('\n').map((_, n) => n + 1).join('\n'), [code])
  useLayoutEffect(() => {
    if (live && follow.current) box.current!.scrollTop = box.current!.scrollHeight
  }, [code, live])
  const scrolled = () => {
    const b = box.current!
    follow.current = b.scrollHeight - b.scrollTop - b.clientHeight < 40
  }
  return (
    <div className="panel-code" ref={box} onScroll={scrolled} tabIndex={0}>
      <pre aria-hidden>{numbers}</pre>
      <pre><code>{coloured}</code></pre>
    </div>
  )
}
