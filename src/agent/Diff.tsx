import './agent.css'

const kinds: Record<string, string> = { '+': 'added', '-': 'removed' }

/** Changed lines, as the core writes them: the first letter says what happened to the line. */
export function Diff({ text }: { text: string }) {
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
