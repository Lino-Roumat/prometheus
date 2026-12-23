import './agent.css'

const kinds: Record<string, string> = { '+': 'added', '-': 'removed' }

/** Changed lines, as the core writes them: the first letter says what happened to the line. */
export function Diff({ text }: { text: string }) {
  // Keep the entire review scrollable without creating thousands of DOM nodes.
  if (text.length > 100_000) return <pre className="diff"><span>{text}</span></pre>
  const lines = text.replace(/\n$/, '').split('\n')
  return (
    <pre className="diff">
      {lines.map((l, n) => {
        const gap = l === '...'
        return <span key={n} className={gap ? 'gap' : kinds[l[0] ?? ''] ?? ''}>{gap ? '⋯' : l || ' '}{'\n'}</span>
      })}
    </pre>
  )
}
