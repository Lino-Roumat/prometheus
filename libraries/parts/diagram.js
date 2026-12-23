// Draws a diagram in the middle of the page.
{
  const { mermaid } = window
  const style = document.createElement('style')
  style.textContent = 'body{margin:0;min-height:100vh;box-sizing:border-box;padding:24px;display:grid;place-items:center;font-family:system-ui,sans-serif}svg{max-width:100%;height:auto}'
  document.head.append(style)
  mermaid.initialize({ startOnLoad: false, securityLevel: 'strict', theme: 'neutral', fontFamily: 'system-ui, sans-serif' })

  /** The shapes of a box, the longer signs first. */
  const SHAPES = ['([ ])', '[( )]', '[[ ]]', '(( ))', '{{ }}', '[ ]', '{ }', '( )'].map((pair) => {
    const [open, close] = pair.split(' ').map((signs) => signs.replace(/./g, '\\$&'))
    // it ends where a line, a link or another box follows
    return new RegExp(`(?<=\\w${open})(?![[({"/\\\\>])([^"\\n]*?)(?=${close}\\s*(?:$|;|&|:::|[<ox]?[-=~]))`, 'gm')
  })
  const quote = (words) => (/[()[\]{}]/.test(words) ? `"${words}"` : words)
  /** Small models forget the quotes that words with brackets in them need. */
  const quoted = (words) => SHAPES.reduce((all, shape) => all.replace(shape, quote), words.replace(/(?<=\|)([^|"\n]+)(?=\|)/g, quote))

  addEventListener('DOMContentLoaded', async () => {
    const words = document.getElementById('diagram').textContent.trim()
    let first
    for (const attempt of [words, quoted(words)]) {
      try {
        const { svg } = await mermaid.render('drawn', attempt)
        document.body.insertAdjacentHTML('beforeend', svg)
        return
      } catch (e) {
        first ??= e
        // it leaves a drawing of a bomb behind
        document.getElementById('ddrawn')?.remove()
        document.getElementById('drawn')?.remove()
      }
    }
    reportError(first)
  })
}
