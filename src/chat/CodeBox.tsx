import { toJsxRuntime } from 'hast-util-to-jsx-runtime'
import { common, createLowlight } from 'lowlight'
import glsl from 'highlight.js/lib/languages/glsl'
import powershell from 'highlight.js/lib/languages/powershell'
import { memo, useMemo } from 'react'
import { Fragment, jsx, jsxs } from 'react/jsx-runtime'
import { text } from '../text'
import { CopyButton } from '../ui/parts'

const painter = createLowlight({ ...common, glsl, powershell })
painter.registerAlias({ glsl: ['fsh', 'vsh', 'frag', 'vert'], typescript: ['tsx'], javascript: ['jsx'] })

/** Beyond this, colouring takes longer than it is worth. */
const LONGEST = 60_000

export function paint(code: string, language: string, file?: string) {
  const name = painter.registered(language) ? language : (file?.split('.').pop() ?? '')
  if (code.length > LONGEST || !painter.registered(name)) return code
  return toJsxRuntime(painter.highlight(name, code), { Fragment, jsx, jsxs })
}

export const CodeBox = memo(function CodeBox({ code, language, file }: { code: string; language: string; file?: string }) {
  const coloured = useMemo(() => paint(code, language, file), [code, language, file])
  return (
    <figure className="code">
      <figcaption><span>{file ?? language}</span><CopyButton words value={code} label={text.copy} /></figcaption>
      <pre tabIndex={0}><code>{coloured}</code></pre>
    </figure>
  )
})
