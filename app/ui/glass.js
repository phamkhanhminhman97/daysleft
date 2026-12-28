"use strict";
/* Liquid Glass for Windows, whose own Acrylic only blurs. The widget lies on the desktop, so what is
   behind it is known: the wallpaper. This draws that part of it again, bent at the edges, lit along
   the rim and tinted just enough for the words on it. It draws only when something has changed. */
const glass = (() => {
  const canvas = document.querySelector("#glass"), words = document.querySelector("#app");
  const BEZEL = 24;
  let gl = null, set = null, wall = null, coarse = null, at = null, size = null, panes = [], tone = "";

  const VERTEX = "#version 300 es\nin vec2 p;void main(){gl_Position=vec4(p,0.,1.);}";
  const FRAGMENT = `#version 300 es
precision highp float;
uniform sampler2D wall;
uniform vec2 size, at, screen;
uniform float scale, bezel, bright;
uniform vec4 pane[2];
uniform float round[2];
out vec4 color;

float edge(vec2 p, vec4 r, float k) {
  vec2 h = r.zw * .5, q = abs(p - r.xy - h) - h + k;
  return length(max(q, 0.)) + min(max(q.x, q.y), 0.) - k;
}
vec3 behind(vec2 p, float soft) {
  vec3 sum = vec3(0.);
  for (int i = 0; i < 32; i++) {
    float f = float(i) + .5, a = f * 2.399963;
    vec2 q = p + sqrt(f / 32.) * soft * vec2(cos(a), sin(a));
    sum += textureLod(wall, clamp((at + q * scale) / screen, .001, .999), log2(1. + soft * .22)).rgb;
  }
  return sum / 32.;
}
void main() {
  vec2 p = vec2(gl_FragCoord.x, size.y - gl_FragCoord.y) / scale;
  color = vec4(0.);
  for (int i = 0; i < 2; i++) {
    vec4 r = pane[i];
    if (r.z <= 0.) continue;
    float d = edge(p, r, round[i]);
    float cover = clamp(.5 - d * scale, 0., 1.);
    if (cover <= 0.) continue;
    vec2 e = vec2(.5, 0.);
    vec2 n = vec2(edge(p + e, r, round[i]) - edge(p - e, r, round[i]), edge(p + e.yx, r, round[i]) - edge(p - e.yx, r, round[i]));
    // In the very middle no edge is nearer than the others, and there is no direction.
    n /= max(length(n), 1e-3);
    // The rim is a rounded slope. Light is bent there by Snell's law and passes straight further in.
    float depth = max(-d, 0.), t = clamp(depth / bezel, 0., 1.), k = 1. - t, k4 = k * k * k * k;
    float slope = 1.15 * k * k * k / pow(max(1. - k4, 1e-3), .75);
    float into = atan(slope), out_ = asin(sin(into) / 1.5);
    float shift = tan(into - out_) * (16. + 26. * pow(max(1. - k4, 0.), .25));
    float soft = mix(1.2, 9., smoothstep(0., 1., t));
    vec3 c = vec3(behind(p - n * shift * .9, soft).r, behind(p - n * shift, soft).g, behind(p - n * shift * 1.1, soft).b);
    const vec3 eye = vec3(.2126, .7152, .0722);
    c = pow(clamp(mix(vec3(dot(c, eye)), c, 1.05), 0., 1.), vec3(2.2));
    // Dark words need a bright ground and light words a dark one: 0.45 and 0.115 leave a contrast of
    // 4.5 for the smallest text. What is on the right side of that already is hardly changed.
    float is = clamp(dot(c, eye), 1e-4, .9999);
    float light = 1. - .55 * (1. - exp((is - 1.) / .55)), dark = .115 * (1. - exp(-is / .115));
    if (bright > .5) {
      // Brighter in its own colour first, and with white only for the rest.
      c *= max(1., min(min(light / is, 1.3), 1. / max(max(c.r, c.g), max(c.b, 1e-4))));
      is = min(dot(c, eye), .9999);
      c = mix(c, vec3(1.), max(light - is, 0.) / (1. - is));
    } else c *= dark / is;
    c = pow(c, vec3(1. / 2.2));
    // One light from the upper left. Glass shows it on the near rim and again on the far one.
    float facing = dot(n, normalize(vec2(-.62, -.78)));
    float lit = pow(abs(facing), 2.5) * (facing > 0. ? 1. : .7);
    float line = 1. - smoothstep(.5, 1.7, depth);
    c += line * (.16 + .8 * lit) * mix(.7, 1., bright);
    c += exp(-depth / 6.) * lit * .2;
    c -= (1. - line) * exp(-depth / 3.5) * (1. - lit) * .1;
    color = vec4(clamp(c, 0., 1.) * cover, cover);
  }
}`;

  function start() {
    gl = canvas.getContext("webgl2", { alpha: true, antialias: false, powerPreference: "low-power" });
    if (!gl || gl.isContextLost()) { gl = null; return false; }
    const program = gl.createProgram();
    for (const [kind, text] of [[gl.VERTEX_SHADER, VERTEX], [gl.FRAGMENT_SHADER, FRAGMENT]]) {
      const shader = gl.createShader(kind);
      gl.shaderSource(shader, text);
      gl.compileShader(shader);
      if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(shader));
      gl.attachShader(program, shader);
    }
    gl.linkProgram(program);
    gl.useProgram(program);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const p = gl.getAttribLocation(program, "p");
    gl.enableVertexAttribArray(p);
    gl.vertexAttribPointer(p, 2, gl.FLOAT, false, 0, 0);
    set = name => gl.getUniformLocation(program, name);
    gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    if (wall) upload();
    return true;
  }
  function upload() {
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, wall.picture);
    gl.generateMipmap(gl.TEXTURE_2D);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR_MIPMAP_LINEAR);
    for (const side of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, side, gl.CLAMP_TO_EDGE);
  }
  // The graphics card can go away for a while, after sleep for example. The panes are plain until then.
  const page = document.documentElement;
  canvas.addEventListener("webglcontextlost", e => { e.preventDefault(); gl = null; page.dataset.flat = ""; });
  canvas.addEventListener("webglcontextrestored", () => { delete page.dataset.flat; draw(); });

  /** Lays the wallpaper out the way Windows does, at half the size of the screen. */
  function hang(desk, image) {
    const { screen, whole, fit, colour } = desk, half = document.createElement("canvas"), g = half.getContext("2d");
    half.width = Math.ceil(screen.width / 2); half.height = Math.ceil(screen.height / 2);
    g.scale(.5, .5);
    g.fillStyle = "rgb(" + colour.join(",") + ")";
    g.fillRect(0, 0, screen.width, screen.height);
    if (image) {
      const span = fit === "span", box = span ? whole : { ...screen }, x = box.x - screen.x, y = box.y - screen.y;
      const across = box.width / image.width, down = box.height / image.height;
      if (fit === "tile") for (let v = 0; v < screen.height; v += image.height) for (let u = 0; u < screen.width; u += image.width) g.drawImage(image, u, v);
      else if (fit === "stretch") g.drawImage(image, x, y, box.width, box.height);
      else {
        const k = fit === "center" ? 1 : fit === "fit" ? Math.min(across, down) : Math.max(across, down), w = image.width * k, h = image.height * k;
        g.drawImage(image, x + (box.width - w) / 2, y + (box.height - h) / 2, w, h);
      }
    }
    const small = document.createElement("canvas"), s = small.getContext("2d", { willReadFrequently: true });
    small.width = 96; small.height = Math.max(1, Math.round(96 * screen.height / screen.width));
    s.imageSmoothingQuality = "high";
    s.drawImage(half, 0, 0, small.width, small.height);
    coarse = { width: small.width, height: small.height, data: s.getImageData(0, 0, small.width, small.height).data };
    wall = { screen, picture: half };
    if (gl) upload();
  }

  /** Dark words or light ones, by how bright the wallpaper is under the panes. */
  function choose() {
    const { screen } = wall, linear = v => (v / 255) ** 2.2;
    const cell = (v, from, long, count) => Math.max(0, Math.min(count - 1, Math.floor((v - from) / long * count)));
    let sum = 0, count = 0;
    for (const p of panes) {
      const across = v => cell(at.x + v * at.scale, screen.x, screen.width, coarse.width), down = v => cell(at.y + v * at.scale, screen.y, screen.height, coarse.height);
      for (let y = down(p.top); y <= down(p.top + p.height); y++) for (let x = across(p.left); x <= across(p.left + p.width); x++) {
        const i = (y * coarse.width + x) * 4, [r, g, b] = coarse.data.subarray(i, i + 3);
        sum += .2126 * linear(r) + .7152 * linear(g) + .0722 * linear(b); count++;
      }
    }
    // The way back is longer, so that it does not flicker while the widget is carried over a border.
    tone = sum / count > (tone === "light" ? .17 : tone === "dark" ? .25 : .21) ? "light" : "dark";
  }

  function draw() {
    if (!wall || !at) return;
    if (!panes.length) { words.style.colorScheme = ""; return; }
    choose();
    words.style.colorScheme = tone;
    if (!gl && !start()) { page.dataset.flat = ""; return; }
    delete page.dataset.flat;
    const w = Math.round(size.width * at.scale), h = Math.round(size.height * at.scale);
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w; canvas.height = h;
      canvas.style.width = size.width + "px"; canvas.style.height = size.height + "px";
    }
    gl.viewport(0, 0, w, h);
    gl.uniform2f(set("size"), w, h);
    gl.uniform2f(set("at"), at.x - wall.screen.x, at.y - wall.screen.y);
    gl.uniform2f(set("screen"), wall.screen.width, wall.screen.height);
    gl.uniform1f(set("scale"), at.scale);
    gl.uniform1f(set("bezel"), BEZEL);
    gl.uniform1f(set("bright"), tone === "light" ? 1 : 0);
    gl.uniform4fv(set("pane"), [0, 1].flatMap(i => panes[i] ? [panes[i].left, panes[i].top, panes[i].width, panes[i].height] : [0, 0, 0, 0]));
    gl.uniform1fv(set("round"), [0, 1].map(i => panes[i]?.radius ?? 0));
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  return {
    hang(desk, image) { hang(desk, image); draw(); },
    /** Where the panes are on the page, and where the page is on the screen. What is null stays. */
    lay(list, page, place) { panes = list ?? panes; size = page ?? size; at = place ?? at; draw(); },
  };
})();
