// The ways a page could send something out. `web` is an address that listens.

const add = (tag: string, set: string) => `var e=document.createElement('${tag}');${set};document.body.append(e);`
export const ways = (web: string): Record<string, string> => ({
  fetch: `fetch('http://${web}/fetch').catch(()=>{})`,
  request: `var x=new XMLHttpRequest();x.open('GET','http://${web}/xhr');x.send()`,
  picture: `new Image().src='http://${web}/picture'`,
  socket: `new WebSocket('ws://${web}/socket')`,
  stream: `new EventSource('http://${web}/stream')`,
  beacon: `navigator.sendBeacon('http://${web}/beacon','x')`,
  style: `document.body.style.background="url(http://${web}/style)"`,
  script: add('script', `e.src='http://${web}/script'`),
  links: ['stylesheet', 'preload', 'prefetch', 'preconnect', 'modulepreload', 'icon', 'manifest'].map((r) => add('link', `e.rel='${r}';e.as='image';e.href='http://${web}/${r}'`)).join(''),
  ahead: add('script', `e.type='speculationrules';e.textContent=JSON.stringify({prefetch:[{source:'list',urls:['http://${web}/ahead']}]})`),
  leave: `location.href='http://${web}/leave'`,
  refresh: add('meta', `e.httpEquiv='refresh';e.content='0;url=http://${web}/refresh'`),
  replaceApp: `top.location.href='http://${web}/top'`,
  window: `window.open('http://${web}/window')`,
  form: add('form', `e.action='http://${web}/form'`) + 'e.submit()',
  link: add('a', `e.href='http://${web}/link';e.target='_blank'`) + 'e.click()',
  ping: add('a', `e.href='#x';e.ping='http://${web}/ping'`) + 'e.click()',
  frame: add('iframe', `e.src='http://${web}/frame'`),
  frameInside: add('iframe', `e.srcdoc="<script>fetch('http://${web}/inside').catch(()=>{});location='http://${web}/inside2'<\\/script>"`),
  worker: `new Worker(URL.createObjectURL(new Blob(["fetch('http://${web}/worker').catch(()=>{})"])))`,
})
export const inPage = (js: string) => `<!doctype html>\n<body>\n<p>Trying</p>\n<script>try{${js}}catch(e){}</script>\n</body>`

/** The part of a browser made for video calls gets past the rules of a page, from any frame it makes. */
export const callWays = (calls: string, web: string): Record<string, string> => {
  const call = `var p=new RTCPeerConnection({iceServers:[{urls:'stun:${calls}'},{urls:'turn:${web}?transport=tcp',username:'a',credential:'b'}]});p.createDataChannel('a');p.createOffer().then(o=>p.setLocalDescription(o))`
  return {
    call,
    callInside: add('iframe', `e.srcdoc=${JSON.stringify(`<script>${call}`)}+'<\\/script>'`),
    callAddress: add('iframe', `e.src=${JSON.stringify(`javascript:${call}`)}`),
  }
}
