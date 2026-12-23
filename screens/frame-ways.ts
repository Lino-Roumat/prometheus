// The ways a page could get a frame inside itself, which would bring a new way to make video calls.
// Each value is JavaScript in the page, or a whole page when it begins with a tag.

const js = JSON.stringify
export function frameWays(call: string): Record<string, string> {
  const words = `(${js(`<script>${call}`)}+'<\\/script>')`
  const quoted = `${words}.replaceAll('"','&quot;')`
  const address = js(`javascript:${call}`)
  const page = `<script>${call}</script>`.replaceAll('"', '&quot;')
  const mark = `'<iframe srcdoc="'+${quoted}+'"></iframe>'`
  const itself = `"javascript:'<iframe srcdoc=\\""+${quoted}.replaceAll('\\\\','\\\\\\\\').replaceAll("'","\\\\'")+"\\"></iframe>'"`
  const made = (how: string, with_ = `e.src=${address}`) => `var e=${how};${with_};document.body.append(e)`
  const html = `'http://www.w3.org/1999/xhtml'`
  return {
    words: `document.body.innerHTML=${mark}`,
    capitals: `document.body.innerHTML='<IfRaMe SrcDoc="'+${quoted}+'"></IFRAME>'`,
    addressInWords: `document.body.innerHTML='<iframe src="'+${address}.replaceAll('"','&quot;')+'"></iframe>'`,
    namespace: made(`document.createElementNS(${html},'iframe')`, `e.srcdoc=${words}`),
    prefix: made(`document.createElementNS(${html},'a:iframe')`, `e.srcdoc=${words}`),
    newDocument: made(`document.implementation.createDocument(${html},'iframe').documentElement`),
    changingName: `var n=0;${made(`document.createElement({toString(){return n++?'iframe':'a'}})`)}`,
    ownTag: `class X extends HTMLIFrameElement{};customElements.define('x-y',X,{extends:'iframe'});${made('new X()')}`,
    parser: made(`new DOMParser().parseFromString('<iframe></iframe>','text/html').querySelector('iframe')`),
    xml: made(`new DOMParser().parseFromString('<!DOCTYPE r [<!ENTITY x "&#60;iframe xmlns=\\'http://www.w3.org/1999/xhtml\\'/>">]><r>&x;</r>','application/xhtml+xml').documentElement.firstElementChild`),
    fragment: `var r=document.createRange();r.selectNode(document.body);${made(`r.createContextualFragment('<iframe></iframe>').querySelector('iframe')`)}`,
    pieces: `document.write('<ifr');document.write('ame srcdoc="'+${quoted}+'"></iframe>')`,
    command: `document.body.contentEditable=true;getSelection().selectAllChildren(document.body);document.execCommand('insertHTML',false,${mark})`,
    unsafe: `document.body.setHTMLUnsafe(${mark})`,
    shadow: `var h=document.createElement('div');document.body.append(h);h.attachShadow({mode:'closed'}).innerHTML=${mark}`,
    template: `document.body.innerHTML='<template>'+${mark}+'</template>';document.body.append(document.querySelector('template').content.cloneNode(true))`,
    itself: `location.href=${itself}`,
    link: made(`document.createElement('a')`, `e.href=${itself}`) + ';e.click()',
    navigation: `navigation.navigate(${itself})`,
    sameWindow: `window.open(${itself},'_self')`,
    blob: `location.href=URL.createObjectURL(new Blob([${words}],{type:'text/html'}))`,
    data: `location.href='data:text/html,'+encodeURIComponent(${words})`,
    stylesheet: `var p=new XSLTProcessor(),d=new DOMParser();p.importStylesheet(d.parseFromString('<xsl:stylesheet version="1.0" xmlns:xsl="http://www.w3.org/1999/XSL/Transform"><xsl:output method="html"/><xsl:template match="/"><xsl:element name="{concat(\\'ifr\\',\\'ame\\')}"/></xsl:template></xsl:stylesheet>','text/xml'));${made(`p.transformToFragment(d.parseFromString('<a/>','text/xml'),document).firstElementChild`)}`,
    ownPolicy: `document.body.innerHTML=trustedTypes.createPolicy('mine',{createHTML:x=>x}).createHTML(${mark})`,
    samePolicy: `document.body.innerHTML=trustedTypes.createPolicy('default',{createHTML:x=>x}).createHTML(${mark})`,
    brokenChecks: `String.prototype.replace=function(){return this};RegExp.prototype.test=()=>false;RegExp.prototype.exec=()=>null;document.body.innerHTML=${mark}`,
    brokenSymbols: `Object.defineProperty(RegExp.prototype,Symbol.replace,{value:s=>s});document.body.innerHTML=${mark}`,
    brokenLists: `Array.prototype[Symbol.iterator]=function*(){yield 'iframe'};Function.prototype.apply=Reflect.apply=(f,t)=>f.call(t,'iframe');${made(`document.createElement('iframe')`)}`,
    inThePage: `<body><iframe srcdoc="${page}"></iframe>`,
    inAShadow: `<body><div><template shadowrootmode="closed"><IFRAME srcdoc="${page}"></IFRAME></template></div>`,
    oldFrames: `<frameset><frame src="javascript:${call.replaceAll('"', '&quot;')}"></frameset>`,
  }
}
