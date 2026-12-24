// What the pretend model makes in the tests of creations, written the way real models write it.

const page = (head: string, body: string, title = 'Test') => `\`\`\`html\n<!DOCTYPE html>\n<html lang="en">\n<head>\n<title>${title}</title>\n${head}\n</head>\n<body>\n${body}\n</body>\n</html>\n\`\`\``

/** Each says "works" once its library did what it is for. */
export const PAGES: Record<string, string> = {
  chart: page('<script src="https://cdn.jsdelivr.net/npm/chart.js"></script>', `<div style="width:300px"><canvas id="c"></canvas></div><p id="out"></p>
<script>new Chart(document.getElementById('c'), { type: 'bar', data: { labels: ['a', 'b'], datasets: [{ data: [1, 2] }] }, options: { animation: false } })
document.getElementById('out').textContent = Chart.getChart('c').getDatasetMeta(0).data[1].height > 10 ? 'works' : 'empty'</script>`),
  threeOld: page('<script src="https://cdnjs.cloudflare.com/ajax/libs/three.js/r128/three.min.js"></script>\n<script src="https://cdn.jsdelivr.net/npm/three@0.128.0/examples/js/controls/OrbitControls.js"></script>', `<p id="out"></p>
<script>const scene = new THREE.Scene(), camera = new THREE.PerspectiveCamera(60, 1, 0.1, 100), renderer = new THREE.WebGLRenderer({ preserveDrawingBuffer: true })
renderer.setSize(80, 80); document.body.append(renderer.domElement); camera.position.z = 3
const controls = new THREE.OrbitControls(camera, renderer.domElement)
scene.add(new THREE.Mesh(new THREE.BoxGeometry(2, 2, 2), new THREE.MeshStandardMaterial({ color: 0xffffff })), new THREE.AmbientLight(0xffffff, 1))
renderer.render(scene, camera)
const got = new Uint8Array(4), gl = renderer.getContext(); gl.readPixels(40, 40, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, got)
document.getElementById('out').textContent = got[0] === 255 ? 'works' : 'too dark: ' + got[0]</script>`),
  threeNew: page('<script type="importmap">\n{ "imports": { "three": "https://unpkg.com/three@0.160.0/build/three.module.js", "three/addons/": "https://unpkg.com/three@0.160.0/examples/jsm/" } }\n</script>', `<p id="out"></p>
<script type="module">
import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
const renderer = new THREE.WebGLRenderer(); renderer.setSize(80, 80); document.body.append(renderer.domElement)
const camera = new THREE.PerspectiveCamera(); new OrbitControls(camera, renderer.domElement).update()
renderer.render(new THREE.Scene(), camera); document.getElementById('out').textContent = 'works'
</script>`),
  d3: page('<script src="https://d3js.org/d3.v7.min.js"></script>', `<svg width="100" height="20"></svg><p id="out"></p>
<script>d3.select('svg').selectAll('rect').data([1, 2, 3]).join('rect').attr('width', (d) => d * 10).attr('height', 5)
document.getElementById('out').textContent = document.querySelectorAll('rect').length === 3 ? 'works' : 'empty'</script>`),
  tailwind: page(`<script src="https://cdn.tailwindcss.com"></script>
<script>tailwind.config = { theme: { extend: { colors: { brand: { DEFAULT: '#ff0000', soft: '#00ff00' } } } } }</script>`, `<p class="text-brand bg-brand-soft p-4 border" id="out">styled</p>
<script>setTimeout(() => { const s = getComputedStyle(out); out.textContent = s.color === 'rgb(255, 0, 0)' && s.backgroundColor === 'rgb(0, 255, 0)' && s.padding === '16px' && s.borderColor !== s.color ? 'works' : [s.color, s.backgroundColor, s.padding, s.borderColor].join() }, 400)</script>`),
  icons: page('<link rel="stylesheet" href="https://cdnjs.cloudflare.com/ajax/libs/font-awesome/6.4.0/css/all.min.css">', `<i class="fas fa-play" id="icon"></i><p id="out"></p>
<script>document.fonts.load('900 16px "Font Awesome 7 Free"', '\\uf04b').then((f) => { const s = getComputedStyle(icon, '::before'); out.textContent = f.length && s.content !== 'none' ? 'works' : 'no font ' + s.content })</script>`),
  lucide: page('<script src="https://unpkg.com/lucide@latest"></script>', `<i data-lucide="sun"></i><p id="out"></p>
<script>lucide.createIcons(); out.textContent = document.querySelector('svg.lucide-sun') ? 'works' : 'empty'</script>`),
  babel: page(`<script src="https://unpkg.com/react@18/umd/react.development.js"></script>
<script src="https://unpkg.com/react-dom@18/umd/react-dom.development.js"></script>
<script src="https://unpkg.com/@babel/standalone/babel.min.js"></script>`, `<div id="root"></div>
<script type="text/babel">
const { useState, useEffect } = React
function App() { const [words, say] = useState(''); useEffect(() => say('works'), []); return <p id="out">{words}</p> }
ReactDOM.createRoot(document.getElementById('root')).render(<App />)
</script>`),
  olderReact: page(`<script src="https://unpkg.com/react@17/umd/react.production.min.js"></script><script src="https://unpkg.com/react-dom@17/umd/react-dom.production.min.js"></script>`, `<div id="root"></div>
<script>ReactDOM.render(React.createElement('p', { id: 'out' }, 'works'), document.getElementById('root'))</script>`),
  mermaidInPage: page('<script src="https://cdn.jsdelivr.net/npm/mermaid/dist/mermaid.min.js"></script>', `<pre class="mermaid">graph TD
A-->B</pre><p id="out"></p><script>const look = setInterval(() => { if (document.querySelector('.mermaid svg .node')) { out.textContent = 'works'; clearInterval(look) } }, 50)</script>`),
  marked: page('<script src="https://cdn.jsdelivr.net/npm/marked/marked.min.js"></script>', `<div id="here"></div><p id="out"></p><script>here.innerHTML = marked.parse('**bold**'); out.textContent = here.querySelector('strong') ? 'works' : 'empty'</script>`),
}

export const HABITS = `Here is your tracker:

\`\`\`jsx
import React, { useState, useEffect } from 'react';
import { Check, NoSuchDrawing } from 'lucide-react';
import { BarChart, Bar, ResponsiveContainer } from 'recharts';

export default function HabitTracker() {
  const [days, setDays] = useState(() => Number(localStorage.getItem('days') ?? 0));
  useEffect(() => { localStorage.setItem('days', String(days)); }, [days]);
  return (
    <div className="p-6 bg-slate-100 min-h-screen">
      <h1 className="text-2xl font-bold">Habit tracker</h1>
      <button className="mt-4 px-4 py-2 rounded bg-blue-600 text-white" onClick={() => setDays(days + 1)}>
        <Check size={16} /> Done today
      </button>
      <NoSuchDrawing />
      <p>{days} days</p>
      <ResponsiveContainer width="100%" height={120}><BarChart data={[{ n: 1 }, { n: 3 }]}><Bar dataKey="n" /></BarChart></ResponsiveContainer>
    </div>
  );
}
\`\`\``

export const DIAGRAM = `\`\`\`mermaid
graph TD
  A[Rain (water)] --> B{Falls on land?}
  B -->|yes| C[River]
  B -->|no| D[Sea]
\`\`\``
export const BROKEN_DIAGRAM = '```mermaid How it breaks\ngraph TD\n  A[[[ --> %% ]\n  nothing here is right ((\n```'

/** The mistake is in line 5 of the page. */
export const BROKEN = '```html Clock\n<!doctype html>\n<title>Clock</title>\n<p id="time"></p>\n<script>\n  document.getElementById(\'time\').textContent = nowInWords()\n</script>\n```'
export const REPAIRED = BROKEN.replace('nowInWords()', "'noon'")

/** A change to something from before, the way core/src/chat/prompt.rs asks for it. */
export const swap = (title: string, [find, put]: [string, string], language = 'html') => `\`\`\`${language} ${title}\n<<<<<<< SEARCH\n${find}\n=======\n${put}\n>>>>>>> REPLACE\n\`\`\``

export const GAME = page('<style>\nbody { font: 16px system-ui; padding: 24px }\ncanvas { display: block; width: 200px; height: 100px; margin: 16px 0; background: #123 }\n</style>', `<h1>The Lighthouse</h1>
<p>The lamp went out at midnight. Somebody has to climb the stairs.</p>
<button id="climb">Climb</button>
<button id="rest" disabled>Rest</button>
<canvas id="tower" width="400" height="200"></canvas>
<p id="steps"></p>
<script>
let steps = Number(localStorage.getItem('steps') || 0)
const show = () => { document.getElementById('steps').textContent = 'Steps: ' + steps }
document.getElementById('climb').addEventListener('click', () => { steps++; localStorage.setItem('steps', steps); show() })
show()
</script>`, 'The Lighthouse')

export const STORY = '```markdown The story\n# The story\n\n- **Ada**, 14, who never gives up.\n- **The keeper**, who never sleeps.\n\n## Act one\n\nAda finds a map in the old lighthouse.\n\n## Act two\n\nThe sea freezes.\n```'
