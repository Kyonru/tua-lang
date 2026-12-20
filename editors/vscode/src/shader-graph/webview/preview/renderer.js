"use strict";

// Draws preview probes with WebGL. The probe units are LÖVE 11.5's own GLES
// wrapping of the shader, so this file only supplies what LÖVE's renderer
// would: built-in uniforms, vertex attributes, textures and blend state.

const { blendState, screenSize, orthographic, multiply, grid, translation, powerOfTwo, constantColor, uniformValue } = require("./love-state");

const MAX_PROGRAMS = 16;
const ATTRIBUTES = ["VertexPosition", "VertexTexCoord", "VertexColor", "ConstantColor"];
const SAMPLERS = { SAMPLER_2D_ARRAY: "ArrayImage", SAMPLER_CUBE: "CubeImage", SAMPLER_3D: "VolumeImage" };

const MAX_SURFACES = 9;

// Draws a picture as love.graphics.draw does without a shader. It also adds
// the light of a second picture and applies the Display options, so they show
// the finished result of several draws.
const PLAIN = {
  language: "glsl1",
  vertex: `attribute vec4 VertexPosition, VertexTexCoord, VertexColor, ConstantColor;
uniform mat4 ClipSpaceFromLocal;
varying vec4 color;
varying vec2 uv;
void main() {
  color = VertexColor * ConstantColor;
  uv = VertexTexCoord.st;
  gl_Position = ClipSpaceFromLocal * VertexPosition;
}`,
  pixel: `precision highp float;
uniform sampler2D MainTex, tuaLight;
uniform float tuaLit, tuaProbeSigned, tuaProbeRange;
uniform int tuaProbeChannel;
varying vec4 color;
varying vec2 uv;
void main() {
  vec4 c = texture2D(MainTex, uv) * color;
  c.rgb += texture2D(tuaLight, uv).rgb * tuaLit;
  if (tuaProbeRange > 0.5 && any(greaterThan(c, vec4(1.0)))) c = vec4(1.0, 0.45, 0.0, 1.0);
  else {
    if (tuaProbeChannel > 0) c = vec4(vec3(tuaProbeChannel == 1 ? c.r : tuaProbeChannel == 2 ? c.g : tuaProbeChannel == 3 ? c.b : c.a), 1.0);
    if (tuaProbeSigned > 0.5) c.rgb = c.rgb * 0.5 + 0.5;
  }
  gl_FragColor = c;
}`,
};

class PreviewError extends Error {}

// GLSL ES requires a uniform used by both stages to have one precision. LÖVE
// declares vertex floats highp and pixel floats mediump on GLES, so strict
// mobile drivers refuse to link these shaders too. Say how to fix it.
function linkMessage(log) {
  const mismatch = /Precisions of uniform '([^']+)' differ/.exec(log);
  if (!mismatch) return "Preview link: " + log;
  return "'" + mismatch[1] + "' is used in both stages with different precision (highp in vertex, mediump in pixel). "
    + "Strict GLES drivers refuse to link this. Declare it with one precision for both stages, for example "
    + "'extern mediump float " + mismatch[1] + ";', which every GLES device supports.";
}

class PreviewRenderer {
  // `api` is "webgl" for GLSL 1.00 units and "webgl2" for GLSL 3.00 ES units.
  // WebGL 2 does not offer OES_standard_derivatives to #version 100 shaders,
  // while LÖVE on GLES 2 enables it, so each language gets its own context.
  constructor(document, api = "webgl") {
    this.api = api;
    this.canvas = document.createElement("canvas");
    this.canvas.width = this.canvas.height = 256;
    this.programs = new Map();
    this.textures = new WeakMap();
    this.listeners = new Set();
    this.canvas.addEventListener("webglcontextlost", event => {
      event.preventDefault();
      this.lost = true;
      this.programs.clear();
      this.textures = new WeakMap();
      this.notify();
    });
    this.canvas.addEventListener("webglcontextrestored", () => {
      this.lost = false;
      this.setup();
      this.notify();
    });
    this.setup();
  }

  setup() {
    const options = { alpha: true, premultipliedAlpha: false, antialias: false, preserveDrawingBuffer: false };
    this.gl = this.canvas.getContext(this.api, options);
    this.webgl2 = typeof WebGL2RenderingContext !== "undefined" && this.gl instanceof WebGL2RenderingContext;
    if (!this.gl) return;
    const gl = this.gl;
    if (!this.webgl2) {
      // LÖVE's preamble enables derivatives when the extension exists.
      gl.getExtension("OES_standard_derivatives");
      this.minmax = gl.getExtension("EXT_blend_minmax");
    }
    this.parallel = gl.getExtension("KHR_parallel_shader_compile");
    // Upload image bytes as LÖVE does: straight alpha, no color conversion.
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
    gl.pixelStorei(gl.UNPACK_COLORSPACE_CONVERSION_WEBGL, gl.NONE);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
    this.buffer = gl.createBuffer();
    this.indexes = gl.createBuffer();
    this.blanks = new Map();
    this.surfaces = new Map();
    this.white = this.texture({ width: 1, height: 1, white: true }, "linear", "clamp");
  }

  onChange(listener) {
    this.listeners.add(listener);
    return () => this.listeners.delete(listener);
  }

  notify() {
    for (const listener of this.listeners) listener();
  }

  get unavailable() {
    if (!this.gl) return this.api === "webgl2" ? "This shader needs WebGL 2 to preview." : "WebGL is unavailable in this editor.";
    if (this.lost) return "Preview paused: the GPU context was reset.";
    return undefined;
  }

  // Start compiling once per probe. With KHR_parallel_shader_compile the
  // driver compiles off the main thread and `settle` polls for completion,
  // so typing never waits on a large probe. Errors keep LÖVE's user lines.
  program(probe) {
    const reason = this.unavailable;
    if (reason) throw new PreviewError(reason);
    if (probe.language === "glsl3" && !this.webgl2) throw new PreviewError("This shader needs WebGL 2 to preview.");
    const key = probe.vertex + "\u0000" + probe.pixel;
    const cached = this.programs.get(key);
    if (cached) {
      this.programs.delete(key);
      this.programs.set(key, cached);
      return cached;
    }
    const gl = this.gl;
    const shader = (type, source) => {
      const item = gl.createShader(type);
      gl.shaderSource(item, source);
      gl.compileShader(item);
      return item;
    };
    const vertex = shader(gl.VERTEX_SHADER, probe.vertex);
    const pixel = shader(gl.FRAGMENT_SHADER, probe.pixel);
    const program = gl.createProgram();
    gl.attachShader(program, vertex);
    gl.attachShader(program, pixel);
    ATTRIBUTES.forEach((name, i) => gl.bindAttribLocation(program, i, name));
    gl.linkProgram(program);
    // The prelude defines tuaProbe_index; a second mention checks an index.
    const entry = { program, vertex, pixel, pending: true, indexes: probe.pixel.split("tuaProbe_index(").length > 2 };
    this.programs.set(key, entry);
    while (this.programs.size > MAX_PROGRAMS) {
      const [oldest, value] = this.programs.entries().next().value;
      this.release(value);
      this.programs.delete(oldest);
    }
    if (!this.parallel) this.settle(entry);
    return entry;
  }

  // Finish a program once the driver is done. Returns false while it is
  // still compiling; afterwards `entry.error` or its uniforms are set.
  // `wait` blocks until then, for a program that compiles at once.
  settle(entry, wait = false) {
    if (!entry.pending) return true;
    const gl = this.gl;
    if (!wait && this.parallel && !gl.getProgramParameter(entry.program, this.parallel.COMPLETION_STATUS_KHR)) return false;
    entry.pending = false;
    const failed = (item, label) => {
      if (gl.getShaderParameter(item, gl.COMPILE_STATUS)) return undefined;
      return label + " preview: " + (gl.getShaderInfoLog(item) || "Unknown compile error").trim();
    };
    // A linked program compiled. Every shader query waits for the GPU process,
    // so ask only to explain a failure.
    if (!gl.getProgramParameter(entry.program, gl.LINK_STATUS)) {
      entry.error = failed(entry.vertex, "Vertex") || failed(entry.pixel, "Pixel")
        || linkMessage((gl.getProgramInfoLog(entry.program) || "Unknown link error").trim());
    }
    gl.deleteShader(entry.vertex);
    gl.deleteShader(entry.pixel);
    entry.vertex = entry.pixel = undefined;
    if (entry.error) {
      gl.deleteProgram(entry.program);
      entry.program = undefined;
      return true;
    }
    entry.uniforms = new Map();
    const count = gl.getProgramParameter(entry.program, gl.ACTIVE_UNIFORMS);
    for (let i = 0; i < count; i++) {
      const info = gl.getActiveUniform(entry.program, i);
      entry.uniforms.set(info.name.replace(/\[0\]$/, ""), {
        location: gl.getUniformLocation(entry.program, info.name), type: info.type, size: info.size,
      });
    }
    entry.time = entry.uniforms.has("time");
    // What love.graphics.draw(sprite) cannot supply: another kind of texture,
    // and vertex attributes that only a custom mesh has.
    const main = entry.uniforms.get("MainTex");
    entry.texture = main && Object.entries(SAMPLERS).find(([key]) => gl[key] === main.type)?.[1];
    entry.attributes = [];
    for (let i = 0; i < gl.getProgramParameter(entry.program, gl.ACTIVE_ATTRIBUTES); i++) {
      const { name } = gl.getActiveAttrib(entry.program, i);
      if (!ATTRIBUTES.includes(name) && !name.startsWith("gl_")) entry.attributes.push(name);
    }
    return true;
  }

  // White textures for images the game has not sent, as LÖVE binds them.
  // `type` is a sampler's active uniform type; other types have none.
  blank(type) {
    const gl = this.gl;
    if (type === gl.SAMPLER_2D) return { target: gl.TEXTURE_2D, texture: this.white };
    const target = type === gl.SAMPLER_CUBE ? gl.TEXTURE_CUBE_MAP
      : this.webgl2 && type === gl.SAMPLER_3D ? gl.TEXTURE_3D
        : this.webgl2 && type === gl.SAMPLER_2D_ARRAY ? gl.TEXTURE_2D_ARRAY : undefined;
    if (!target) return undefined;
    let texture = this.blanks.get(target);
    if (!texture) {
      const pixel = new Uint8Array([255, 255, 255, 255]);
      texture = gl.createTexture();
      gl.bindTexture(target, texture);
      if (target === gl.TEXTURE_CUBE_MAP) {
        for (let face = 0; face < 6; face++) {
          gl.texImage2D(gl.TEXTURE_CUBE_MAP_POSITIVE_X + face, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
        }
      } else {
        gl.texImage3D(target, 0, gl.RGBA, 1, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, pixel);
      }
      gl.texParameteri(target, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      this.blanks.set(target, texture);
    }
    return { target, texture };
  }

  release(entry) {
    const gl = this.gl;
    if (entry.vertex) gl.deleteShader(entry.vertex);
    if (entry.pixel) gl.deleteShader(entry.pixel);
    if (entry.program) gl.deleteProgram(entry.program);
  }

  // An offscreen picture like love.graphics.newCanvas(width, height), with its
  // default linear filter. Thumbnails and the Preview tab keep their own.
  surface(name, width, height) {
    const gl = this.gl;
    const key = name + ":" + width + "x" + height;
    let surface = this.surfaces.get(key);
    this.surfaces.delete(key);
    if (!surface) {
      surface = { width, height, texture: gl.createTexture(), framebuffer: gl.createFramebuffer() };
      gl.bindTexture(gl.TEXTURE_2D, surface.texture);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, width, height, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      for (const side of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, side, gl.LINEAR);
      for (const axis of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, axis, gl.CLAMP_TO_EDGE);
      gl.bindFramebuffer(gl.FRAMEBUFFER, surface.framebuffer);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, surface.texture, 0);
    }
    this.surfaces.set(key, surface);
    if (this.surfaces.size > MAX_SURFACES) {
      const [oldest, { texture, framebuffer }] = this.surfaces.entries().next().value;
      gl.deleteTexture(texture);
      gl.deleteFramebuffer(framebuffer);
      this.surfaces.delete(oldest);
    }
    return surface;
  }

  texture(source, filter = "linear", wrap = "clamp") {
    if (source.framebuffer) return source.texture;
    const gl = this.gl;
    // WebGL 1 draws such a texture as black, while desktop LÖVE repeats it.
    // The controller picks WebGL 2 here unless the shader needs derivatives.
    if (wrap !== "clamp" && !this.webgl2 && !(powerOfTwo(source.width) && powerOfTwo(source.height))) {
      throw new PreviewError("This editor cannot repeat a " + source.width + " × " + source.height
        + " image in a shader that uses dFdx, dFdy or fwidth. Use clamp, or an image with power-of-two sides.");
    }
    const holder = source.white ? this : source;
    const key = filter + ":" + wrap;
    let byKey = this.textures.get(holder);
    if (!byKey) this.textures.set(holder, byKey = new Map());
    let texture = byKey.get(key);
    if (texture && !source.dirty) return texture;
    texture ||= gl.createTexture();
    gl.bindTexture(gl.TEXTURE_2D, texture);
    if (source.white) {
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([255, 255, 255, 255]));
    } else {
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source);
    }
    const mode = filter === "nearest" ? gl.NEAREST : gl.LINEAR;
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, mode);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, mode);
    const wrapMode = { repeat: gl.REPEAT, mirroredrepeat: gl.MIRRORED_REPEAT }[wrap] || gl.CLAMP_TO_EDGE;
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, wrapMode);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, wrapMode);
    byKey.set(key, texture);
    if (source.dirty) source.dirty = false;
    return texture;
  }

  // Draw a shader that a game uses twice, sending passDirection across and
  // then down at half size, and adding the result to the picture. Shows the
  // finished picture, or the result of one draw stretched over it.
  drawPasses(entry, scene) {
    const width = Math.max(1, Math.round(scene.width)), height = Math.max(1, Math.round(scene.height));
    const plain = this.program(PLAIN);
    this.settle(plain, true);
    if (plain.error) throw new PreviewError(plain.error);
    // Display options wait for the last step.
    const step = { ...scene, channel: 0, signed: false, range: false, mesh: 1, margin: 0, target: "canvas", literals: [] };
    // Uniforms keep their last value, so every plain draw sets its light.
    const lit = image => [{ name: "tuaLight", type: "Image", image }, { name: "tuaLit", type: "float", value: image ? 1 : 0 }];
    const picture = this.surface("picture", width, height);
    this.draw(plain, { ...step, width, height, surface: picture, opaque: true, inputs: lit() });
    Object.assign(step, { region: undefined, tint: undefined, blend: "alpha" });
    const pass = (name, sprite, direction, w, h) => {
      const surface = this.surface(name, Math.max(1, Math.floor(width / 2)), Math.max(1, Math.floor(height / 2)));
      this.draw(entry, { ...step, inputs: scene.inputs, literals: scene.literals, sprite, direction, surface, width: w ?? surface.width, height: h ?? surface.height });
      return surface;
    };
    let light = pass("across", picture, [1, 0], width / 2, height / 2);
    if (scene.passes !== "across") light = pass("down", light, [0, 1]);
    const finished = scene.passes === "finished";
    return this.draw(plain, { ...step, width, height, target: scene.target, channel: scene.channel, signed: scene.signed, range: scene.range,
      opaque: true, sprite: finished ? picture : light,
      inputs: lit(finished ? light : undefined) });
  }

  // Draw one probe value the way love.graphics.draw(sprite) would, into the
  // bottom-left corner of the offscreen canvas. Returns the drawn size.
  // `scene.mesh` draws a Mesh of n x n cells instead, `scene.margin` leaves
  // room for vertices that move, `scene.points` draws only the vertices at
  // that size, and `scene.lines` rules the mesh over the result.
  // `scene.surface` draws into an offscreen picture of its own size instead,
  // and `scene.opaque` starts from black.
  draw(entry, scene) {
    const gl = this.gl;
    const margin = scene.margin || 0;
    const { surface } = scene;
    const width = surface?.width ?? Math.max(1, Math.round(scene.width)) + margin * 2;
    const height = surface?.height ?? Math.max(1, Math.round(scene.height)) + margin * 2;
    gl.bindFramebuffer(gl.FRAMEBUFFER, surface?.framebuffer || null);
    if (!surface && (this.canvas.width < width || this.canvas.height < height)) {
      this.canvas.width = Math.max(this.canvas.width, width);
      this.canvas.height = Math.max(this.canvas.height, height);
    }
    gl.viewport(0, 0, width, height);
    gl.disable(gl.SCISSOR_TEST);
    gl.clearColor(0, 0, 0, scene.opaque ? 1 : 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.useProgram(entry.program);

    gl.bindBuffer(gl.ARRAY_BUFFER, this.buffer);
    const mesh = grid(surface ? scene.width : width - margin * 2, surface ? scene.height : height - margin * 2, scene.region, scene.mesh);
    gl.bufferData(gl.ARRAY_BUFFER, mesh.vertices, gl.STREAM_DRAW);
    gl.bindBuffer(gl.ELEMENT_ARRAY_BUFFER, this.indexes);
    const elements = (mode, list) => {
      gl.bufferData(gl.ELEMENT_ARRAY_BUFFER, list, gl.STREAM_DRAW);
      gl.drawElements(mode, list.length, gl.UNSIGNED_SHORT, 0);
    };
    for (let i = 0; i < 3; i++) {
      gl.enableVertexAttribArray(i);
      gl.vertexAttribPointer(i, 4, gl.FLOAT, false, 48, i * 16);
    }
    gl.disableVertexAttribArray(3);
    gl.vertexAttrib4fv(3, constantColor(scene.tint));

    const projection = orthographic(width, height, scene.target);
    const view = translation(margin, margin);
    // A Canvas draw is stored bottom-up, like a LÖVE Canvas texture.
    this.flipped = scene.target === "canvas";
    const set = (name, apply) => {
      const uniform = entry.uniforms.get(name);
      if (uniform) apply(uniform.location);
    };
    set("ViewSpaceFromLocal", l => gl.uniformMatrix4fv(l, false, view));
    set("ClipSpaceFromView", l => gl.uniformMatrix4fv(l, false, projection));
    set("ClipSpaceFromLocal", l => gl.uniformMatrix4fv(l, false, multiply(projection, view)));
    set("ViewNormalFromLocal", l => gl.uniformMatrix3fv(l, false, [1, 0, 0, 0, 1, 0, 0, 0, 1]));
    set("love_ScreenSize", l => gl.uniform4fv(l, screenSize(width, height, scene.target)));
    set("love_PointSize", l => gl.uniform1f(l, scene.points || 1));
    set("tuaProbe", l => gl.uniform1i(l, scene.selector ?? -1));
    set("tuaProbeChannel", l => gl.uniform1i(l, scene.channel || 0));
    set("tuaProbeSigned", l => gl.uniform1f(l, scene.signed ? 1 : 0));
    set("tuaProbeRange", l => gl.uniform1f(l, scene.range ? 1 : 0));
    // 1 paints the value captured at each vertex.
    set("tuaProbeStage", l => gl.uniform1i(l, scene.stage || 0));
    // Which of the canvases that void effect() writes takes the first's place.
    set("tuaProbeCanvas", l => gl.uniform1i(l, scene.canvas || 0));
    // -1 captures a helper value at its first call.
    set("tuaProbeSite", l => gl.uniform1i(l, scene.site ?? -1));

    let unit = 0;
    const bound = new Set();
    const bind = (name, source) => {
      const uniform = entry.uniforms.get(name);
      if (!uniform || uniform.type !== gl.SAMPLER_2D) return;
      bound.add(name);
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(gl.TEXTURE_2D, source ? this.texture(source, scene.filter, scene.wrap) : this.white);
      gl.uniform1i(uniform.location, unit++);
    };
    bind("MainTex", scene.sprite);
    for (const input of scene.inputs || []) {
      if (input.type === "Image") {
        bind(input.name, input.image);
        continue;
      }
      const values = uniformValue(input.type, input.value);
      const uniform = entry.uniforms.get(input.name);
      if (!uniform || !values) continue;
      if (input.type === "int" || input.type === "bool") gl.uniform1i(uniform.location, values[0]);
      else gl[["uniform1fv", "uniform2fv", "uniform3fv", "uniform4fv"][values.length - 1]](uniform.location, values);
    }
    for (const [name, uniform] of entry.uniforms) {
      const blank = !bound.has(name) && this.blank(uniform.type);
      if (!blank) continue;
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(blank.target, blank.texture);
      gl.uniform1iv(uniform.location, new Int32Array(uniform.size).fill(unit++));
    }
    if (scene.direction) set("passDirection", l => gl.uniform2fv(l, scene.direction));
    // Literals being edited, read from uniforms instead of constants.
    for (const [name, value] of scene.literals || []) set(name, l => gl.uniform1f(l, value));
    // While animating, the preview clock drives `time` over any test-set value.
    if (scene.time != null) set("time", l => gl.uniform1f(l, scene.time));

    // Blending stays on for "replace": LÖVE uses SRC_ALPHA, ZERO there in
    // the default alphamultiply mode, so RGB is still multiplied by alpha.
    const blend = blendState(scene.blend || "alpha", scene.alphaMode);
    if ((blend.equation === "MAX" || blend.equation === "MIN") && !this.webgl2 && !this.minmax) {
      throw new PreviewError("The '" + scene.blend + "' blend mode is unavailable in this editor.");
    }
    const equation = blend.equation === "MAX" ? (this.webgl2 ? gl.MAX : this.minmax.MAX_EXT)
      : blend.equation === "MIN" ? (this.webgl2 ? gl.MIN : this.minmax.MIN_EXT) : gl[blend.equation];
    gl.enable(gl.BLEND);
    gl.blendEquation(equation);
    gl.blendFuncSeparate(gl[blend.srcRGB], gl[blend.dstRGB], gl[blend.srcA], gl[blend.dstA]);
    if (scene.points) gl.drawArrays(gl.POINTS, 0, mesh.vertices.length / 12);
    else elements(gl.TRIANGLES, mesh.triangles);
    if (scene.lines) {
      set("tuaProbeStage", l => gl.uniform1i(l, 2));
      gl.disable(gl.BLEND);
      elements(gl.LINES, mesh.lines);
    }
    return { width, height };
  }

  // Copy the last draw into a 2D canvas. The draw sits at the bottom of the
  // offscreen canvas because WebGL's origin is the bottom-left corner.
  copy(context, size, x = 0, y = 0, scale = 1) {
    const sourceY = this.canvas.height - size.height;
    // Enlarged previews keep their pixels sharp.
    context.imageSmoothingEnabled = scale < 1;
    if (!this.flipped) {
      context.drawImage(this.canvas, 0, sourceY, size.width, size.height, x, y, size.width * scale, size.height * scale);
      return;
    }
    context.save();
    context.translate(x, y + size.height * scale);
    context.scale(1, -1);
    context.drawImage(this.canvas, 0, sourceY, size.width, size.height, 0, 0, size.width * scale, size.height * scale);
    context.restore();
  }

  // RGBA bytes of the last draw, top row first, for tests and Copy image.
  pixels(size) {
    const gl = this.gl;
    const bytes = new Uint8Array(size.width * size.height * 4);
    gl.readPixels(0, 0, size.width, size.height, gl.RGBA, gl.UNSIGNED_BYTE, bytes);
    if (this.flipped) return bytes;
    const flipped = new Uint8Array(bytes.length);
    const row = size.width * 4;
    for (let y = 0; y < size.height; y++) flipped.set(bytes.subarray(y * row, y * row + row), (size.height - 1 - y) * row);
    return flipped;
  }
}

module.exports = { PreviewRenderer, PreviewError, linkMessage };
