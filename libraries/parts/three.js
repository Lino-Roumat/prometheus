import * as now from 'three'
import { OrbitControls } from 'three/addons/controls/OrbitControls.js'
import { PointerLockControls } from 'three/addons/controls/PointerLockControls.js'
import { EffectComposer } from 'three/addons/postprocessing/EffectComposer.js'
import { OutputPass } from 'three/addons/postprocessing/OutputPass.js'
import { RenderPass } from 'three/addons/postprocessing/RenderPass.js'
import { UnrealBloomPass } from 'three/addons/postprocessing/UnrealBloomPass.js'

let old = false
class WebGLRenderer extends now.WebGLRenderer {
  constructor(how) {
    super(how)
    if (!old) return
    this.useLegacyLights = true
    this.outputColorSpace = now.LinearSRGBColorSpace
  }
}
const THREE = { ...now, WebGLRenderer, OrbitControls, PointerLockControls, EffectComposer, OutputPass, RenderPass, UnrealBloomPass }
/** Light and colour were counted differently before version 155. A page written for those would be far too dark. */
__prometheus.oldThree = () => {
  old = true
  now.ColorManagement.enabled = false
}
window.THREE = THREE
__prometheus.libraries.three = THREE
