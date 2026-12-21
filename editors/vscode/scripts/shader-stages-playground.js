"use strict";

// Create a small LÖVE project for trying Shader Graph stage wires (M13) by hand,
// then optionally open it in a VS Code Extension Development Host window.
//
//   node editors/vscode/scripts/shader-stages-playground.js [--dir <path>] [--reset] [--open]
//
// Existing playground files are kept unless --reset is passed, so edits made
// while testing survive a second run.

const fs = require("node:fs");
const path = require("node:path");
const { spawnSync } = require("node:child_process");

const extension = path.resolve(__dirname, "..");
const repository = path.resolve(extension, "..", "..");
const args = process.argv.slice(2);
const option = name => {
  const index = args.indexOf(name);
  return index >= 0 ? args[index + 1] : undefined;
};
const root = path.resolve(option("--dir") || path.join(repository, "internal", "shader-stages-playground"));
const reset = args.includes("--reset");

const sample = fs.readFileSync(path.join(repository, "examples/features/src/assets/stage-link.glsl"), "utf8");

const files = {
  "tua.toml": `language = "luau"
source = "src"
out = "build"
main = "main.luau"

[shaders]
validate = "love"
targets = ["desktop", "gles"]
`,
  "src/assets/stage-link.glsl": sample,
  "src/assets/pixel-only.glsl": `// Start here for M13E: add the vertex entry from the graph, then pass pos.xy to band.
#ifdef PIXEL
vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)
{
    vec2 band = uv;
    float blue = 0.25;
    return vec4(band, blue, 1.0) * color;
}
#endif
`,
  "src/assets/vectors.glsl": `// Pass vec3, vec4 and single components between stages.
#ifdef VERTEX
vec4 position(mat4 transform, vec4 pos)
{
    vec3 tint = vec3(VertexTexCoord.x, VertexTexCoord.y, 0.6);
    vec4 rgba = vec4(VertexTexCoord.y, 0.35, VertexTexCoord.x, 0.8);
    return transform * pos;
}
#endif

#ifdef PIXEL
vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)
{
    vec3 col = vec3(0.0);
    vec4 glow = vec4(0.0);
    float alpha = 1.0;
    return vec4(col, alpha) * 0.5 + glow * 0.5;
}
#endif
`,
  // Kept in tua fmt layout so the playground passes `tua fmt --check`.
  "src/main.luau": [
    "-- Press 1, 2 or 3 to switch shaders. Run `tua watch` and `love build`",
    "-- together to see each saved graph edit reload once.",
    "local scanner = ShaderScan.new()",
    "local names = { \"stage-link\", \"pixel-only\", \"vectors\" }",
    "local current = 1",
    "local mesh: Mesh",
    "",
    "local function grid(): Mesh",
    "  local vertices = {}",
    "  local indices = {}",
    "  for y = 0, 8 do",
    "    for x = 0, 8 do",
    "      local u = x / 8",
    "      local v = y / 8",
    "      table.insert(vertices, { u, v, u, v })",
    "      if x < 8 and y < 8 then",
    "        local a = #vertices",
    "        for _, i in ipairs({ a, a + 1, a + 10, a, a + 10, a + 9 }) do",
    "          table.insert(indices, i)",
    "        end",
    "      end",
    "    end",
    "  end",
    "  local result = love.graphics.newMesh(vertices, \"triangles\", \"static\")",
    "  result:setVertexMap(indices)",
    "  return result",
    "end",
    "",
    "function love.load()",
    "  mesh = grid()",
    "  for _, name in ipairs(names) do",
    "    local ok, message = pcall(function()",
    "      scanner:load_shader(name, \"assets/\" .. name .. \".glsl\")",
    "    end)",
    "    if not ok then",
    "      print(message)",
    "    end",
    "  end",
    "end",
    "",
    "function love.update(dt: number)",
    "  scanner:update(dt)",
    "end",
    "",
    "function love.keypressed(key: string)",
    "  local index = tonumber(key)",
    "  if index and names[index] then",
    "    current = index",
    "  end",
    "end",
    "",
    "function love.draw()",
    "  local name = names[current]",
    "  local shader = scanner.s[name]",
    "  local size = math.min(love.graphics.getWidth(), love.graphics.getHeight()) - 80",
    "  if shader then",
    "    love.graphics.setShader(shader)",
    "  end",
    "  love.graphics.push()",
    "  love.graphics.translate(40, 60)",
    "  love.graphics.scale(size)",
    "  love.graphics.draw(mesh)",
    "  love.graphics.pop()",
    "  love.graphics.setShader()",
    "  love.graphics.print(",
    "    current .. \" · \" .. name .. (shader and \"\" or \" (failed to compile, see console)\"),",
    "    40,",
    "    20",
    "  )",
    "end",
    "",
  ].join("\n"),
  "README.md": `# Shader Graph stage wires playground

Open any shader in \`src/assets\` and run **Tua: Open Shader Graph**. To see
the results, run \`tua watch\` in one terminal and \`love build\` in another.
Press 1, 2 or 3 in the game to switch shaders. A saved graph edit reloads
once; layout-only changes do not reload.

## stage-link.glsl (M13C, M13D, M13F)

- Drag the vertex \`gradient\` output to the \`uv\` input of \`band\`, review the
  three changes and apply. Undo once in the GLSL split to remove all three.
- Select the dashed wire. The Inspector shows its type, write and reads.
  Fold Vertex with the heading arrow, then use **Follow** to jump back.
- Choose **Preview Code** to see the vertex write, the declaration and the
  pixel read. It says the value is interpolated, not recomputed per pixel.
- Keyboard only: focus a vertex output handle, press Enter, choose
  **Mark output**, then focus a pixel input and press Space. Focus stays on
  **Apply** in the review. In Controls → Varyings use **Select wire**.
- Rename the varying, change its producer to \`pos.xy\`, replace one read with
  \`uv\` (try \`0.5\` to see an implicit cast refused), then remove it once no
  read remains. Each change previews first and undoes exactly.
- Add a second consumer (\`vec2 other = uv;\`) in GLSL and choose
  **Pass value… → Reuse existing**.
- Try dragging a pixel output to a vertex input: the drag is refused and
  nothing moves.

## pixel-only.glsl (M13E)

- Controls → Varyings → **Add vertex stage…**, or click **Vertex Output** in
  the palette. Review the standard \`position()\` entry, then apply.
- **Pass value…** from \`pos.xy\` to \`band\`.

## vectors.glsl (M13E)

- Pass \`tint\` to \`col\`, \`rgba\` to \`glow\` and the \`a\` channel of \`rgba\` to
  \`alpha\`. A \`vec3\` producer only offers \`vec3\` inputs.

Reset the playground with
\`node editors/vscode/scripts/shader-stages-playground.js --reset\`.
`,
};

let written = 0;
for (const [relative, contents] of Object.entries(files)) {
  const file = path.join(root, relative);
  if (!reset && fs.existsSync(file)) continue;
  fs.mkdirSync(path.dirname(file), { recursive: true });
  fs.writeFileSync(file, contents);
  written++;
}
console.log("Shader stages playground: " + root + " (" + written + " file(s) written)");

if (args.includes("--open")) {
  const code = process.env.CODE || "code";
  const result = spawnSync(code, ["--new-window", "--extensionDevelopmentPath=" + extension, root,
    path.join(root, "README.md"), path.join(root, "src/assets/stage-link.glsl")], { stdio: "inherit" });
  if (result.error || result.status !== 0) {
    console.error("Could not start " + code + ". Open " + root + " with --extensionDevelopmentPath=" + extension);
    process.exitCode = 1;
  }
}
