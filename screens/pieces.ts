// What the pretend model writes in the tests of the side panel.

const water = (height: string) => `\`\`\`glsl water.glsl
#define WAVE_HEIGHT 0.08

// Three waves of different sizes, so no pattern shows.
float wave(vec2 p, float t) {
  float h = 0.0;
  h += sin(p.x * 0.6 + t) * ${height};
  h += sin(p.y * 0.9 + t * 1.3) * 0.30;
  h += sin((p.x + p.y) * 1.7 + t * 0.7) * 0.12;
  return h * WAVE_HEIGHT;
}

void main() {
  vec3 pos = gl_Vertex.xyz;
  pos.y += wave(pos.xz, frameTimeCounter);
  gl_Position = gl_ModelViewProjectionMatrix * vec4(pos, 1.0);
}
\`\`\`
`
export const WATER = `Here is the shader with three waves.\n\n${water('0.06')}`
export const CALMER = `The swell is now half as high.\n\n${water('0.03')}`

export const PLAYGROUND = `Here is a small page with the three waves. Move the slider to see what the height does.

\`\`\`html
<!doctype html>
<html lang="en">
<head>
<title>Wave playground</title>
<style>
  body { margin: 0; height: 100vh; display: flex; flex-direction: column; font: 15px system-ui; background: #d4ebf7; color: #12324a; }
  canvas { flex: 1; min-height: 0; width: 100%; }
  label { display: flex; gap: 16px; align-items: center; padding: 18px 20px; background: #fff; }
  input { flex: 1; accent-color: #12324a; }
</style>
</head>
<body>
<canvas id="sea"></canvas>
<label><span id="words">Height 5</span><input id="height" type="range" min="1" max="10" value="5" aria-label="Wave height"></label>
<script>
  const sea = document.getElementById('sea'), pen = sea.getContext('2d'), height = document.getElementById('height')
  height.oninput = () => { document.getElementById('words').textContent = 'Height ' + height.value }
  function draw(time) {
    sea.width = sea.clientWidth; sea.height = sea.clientHeight
    ;['#7cc0e4', '#3d92c9', '#1f5f96'].forEach((colour, n) => {
      pen.fillStyle = colour
      pen.beginPath()
      pen.moveTo(0, sea.height)
      for (let x = 0; x <= sea.width; x += 8) pen.lineTo(x, sea.height * (0.4 + n * 0.17) + Math.sin(x / (90 - n * 18) + time / (900 - n * 200)) * height.value * 4)
      pen.lineTo(sea.width, sea.height)
      pen.fill()
    })
    requestAnimationFrame(draw)
  }
  requestAnimationFrame(draw)
</script>
</body>
</html>
\`\`\`
`

export const GUIDE = `I wrote down how it works, so you can come back to it later.

\`\`\`markdown How the waves work
# How the waves work

Real water never moves as one piece. Large swells pass slowly while small ripples cross them in other directions.

## The three layers

**The swell** is wide and gives the water its height.

**The cross wave** moves in another direction, so the surface stops sliding.

\`\`\`glsl
float h = 0.0;
\`\`\`

## What to change first

Start with the wave height. If you see gaps at the edges of blocks, lower it a little.
\`\`\`
`
