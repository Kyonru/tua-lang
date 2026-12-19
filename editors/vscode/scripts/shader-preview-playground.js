"use strict";

// Create a small LÖVE project for trying Shader Graph previews (M14) by hand,
// then optionally open it in a VS Code Extension Development Host window.
//
//   node editors/vscode/scripts/shader-preview-playground.js [--dir <path>] [--reset] [--open]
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
const root = path.resolve(option("--dir") || path.join(repository, "internal", "shader-preview-playground"));
const reset = args.includes("--reset");

const files = {
  "tua.toml": `language = "luau"
source = "src"
out = "build"
main = "main.luau"

[shaders]
validate = "love"
targets = ["desktop", "gles"]
`,
  "src/assets/waves.glsl": `// Animated values and runtime inputs. Try Play, Signed and each channel.
extern number time;
extern vec2 center;
extern vec3 tint;

vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)
{
    float wave = sin(uv.x * 12.0 + time * 2.0);
    float distanceToCenter = length(uv - center);
    float ring = smoothstep(0.32, 0.3, distanceToCenter);
    vec3 shade = mix(tint, vec3(1.0), 0.5 + 0.5 * wave);
    return vec4(shade * ring, 1.0) * color;
}
`,
  "src/assets/sprite.glsl": `// Samples the sprite, so the Sprite, Filter and Tint settings matter.
vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)
{
    vec4 texel = Texel(image, uv);
    float gray = dot(texel.rgb, vec3(0.299, 0.587, 0.114));
    vec3 toned = mix(vec3(gray), texel.rgb, 0.35);
    return vec4(toned, texel.a) * color;
}
`,
  "src/assets/branches.glsl": `// Branch values show only where they run; loop values show the first pass.
// The left half of broken is NaN and paints magenta.
vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)
{
    float total = 0.0;
    for (int i = 0; i < 4; i++)
    {
        float stride = float(i + 1) * uv.y;
        total += stride * 0.1;
    }
    vec3 result = vec3(total);
    if (uv.x > 0.5)
    {
        float right = uv.y;
        result = vec3(right, 0.2, 0.6);
    }
    float broken = log(uv.x - 0.5);
    return vec4(result, 1.0) * color;
}
`,
  "src/assets/stages.glsl": `// Vertex values explain why they cannot be previewed; pixel values can.
#ifdef VERTEX
vec4 position(mat4 transform, vec4 pos)
{
    vec4 moved = pos + vec4(0.0, 0.0, 0.0, 0.0);
    return transform * moved;
}
#endif

#ifdef PIXEL
vec4 effect(vec4 color, Image image, vec2 uv, vec2 screen)
{
    vec2 cell = fract(uv * 4.0);
    float checker = step(0.5, cell.x) * step(0.5, cell.y);
    return vec4(vec3(checker), 1.0) * color;
}
#endif
`,
  // Kept in tua fmt layout so the playground passes `tua fmt --check`.
  "src/main.luau": [
    "-- Press 1 to 4 to switch shaders. Compare each one with its Shader Graph",
    "-- preview. Run `tua watch` and `love build` together to see edits reload.",
    "local scanner = ShaderScan.new()",
    "local names = { \"waves\", \"sprite\", \"branches\", \"stages\" }",
    "local current = 1",
    "local time = 0",
    "local sprite: Image",
    "",
    "local function checker(): Image",
    "  local data = love.image.newImageData(64, 64)",
    "  data:mapPixel(function(x: number, y: number): (number, number, number, number)",
    "    local on = (math.floor(x / 8) + math.floor(y / 8)) % 2 == 0",
    "    return on and 0.95 or 0.25, x / 63, y / 63, 1",
    "  end)",
    "  return love.graphics.newImage(data)",
    "end",
    "",
    "function love.load()",
    "  sprite = checker()",
    "  -- Literal sends like these seed the Shader Graph Preview tab's inputs.",
    "  local waves = love.graphics.newShader(\"assets/waves.glsl\")",
    "  waves:send(\"center\", { 0.5, 0.5 })",
    "  waves:send(\"tint\", { 0.2, 0.6, 1.0 })",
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
    "  time += dt",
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
    "    ShaderScan.safe_send(shader, \"time\", time)",
    "    ShaderScan.safe_send(shader, \"center\", { 0.5, 0.5 })",
    "    ShaderScan.safe_send(shader, \"tint\", { 0.2, 0.6, 1.0 })",
    "    love.graphics.setShader(shader)",
    "  end",
    "  love.graphics.draw(sprite, 40, 60, 0, size / 64, size / 64)",
    "  love.graphics.setShader()",
    "  love.graphics.print(",
    "    current .. \" · \" .. name .. (shader and \"\" or \" (failed to compile, see console)\"),",
    "    40,",
    "    20",
    "  )",
    "end",
    "",
  ].join("\n"),
  "README.md": `# Shader Graph preview playground

Open any shader in \`src/assets\` and run **Tua: Open Shader Graph**. Previews
render with WebGL from the same GLES program LÖVE 11.5 compiles. To compare
with the game, run \`tua watch\` in one terminal and \`love build\` in another,
and press 1 to 4 to switch shaders. Previews never edit GLSL.

## waves.glsl

- **Pixel Color** shows a thumbnail above its card. Hover \`wave\` and choose
  the eye button: a float paints as gray.
- Open the **Preview** tab beside Inspector and Controls. Select cards and
  watch it follow; choose **Pin**, select another card, then **Unpin**.
  Ctrl/Cmd+Shift-click a card to pin it directly.
- Under **Runtime inputs**, \`center\` and \`tint\` start from the literal
  \`waves:send\` calls in \`main.luau\` and say so. \`time\` is sent from a
  variable, so it starts at zero. Set \`center\` to 0.3, 0.7: the ring moves,
  the GLSL stays the same, and the value is saved in the Default test set.
- **Duplicate** the set, change \`tint\`, then switch sets with the picker.
  **Copy as Lua** copies \`shader:send\` calls for the current set.
- Choose **Play** under Time. Change Speed and Pause.
- Preview \`wave\` with **Signed** on: −1…1 maps to black…white. Pick
  Channel G on Pixel Color to see only the green component.
- Drag the \`12.0\` field sideways on its card: the stripes change while you
  drag, and the GLSL changes once when you release. Shift is faster, Alt is
  slower, and Escape cancels.
- Edit \`12.0\` in the GLSL split. Thumbnails show **Updating…** and then the
  new value. Undo restores them.

## sprite.glsl

- Under **Scene**, switch the sprite between Square, Circle and the others.
  Try Filter nearest, a Tint, and the Background options; the circle's
  transparent corners show the background.
- Preview \`texel\`, \`gray\` and \`toned\` with the eye button.

## branches.glsl

- Preview \`right\`: it appears only on the right half, where the branch runs.
- Preview \`stride\`: it is labeled **First iteration**.
- Preview \`broken\`: the left half is NaN and paints magenta.

## stages.glsl

- Preview a value in \`position()\`. Its card draws a 16 × 16 mesh.
- Select the dashed stage wire. The Inspector shows the value at each vertex
  beside what the pixel stage reads.
- Toggle a preview off and reopen the graph: the choice is kept in the
  \`.tuashader\` layout file, not in GLSL.

Reset the playground with
\`node editors/vscode/scripts/shader-preview-playground.js --reset\`.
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
console.log("Shader preview playground: " + root + " (" + written + " file(s) written)");

if (args.includes("--open")) {
  const code = process.env.CODE || "code";
  const result = spawnSync(code, ["--new-window", "--extensionDevelopmentPath=" + extension, root,
    path.join(root, "README.md"), path.join(root, "src/assets/waves.glsl")], { stdio: "inherit" });
  if (result.error || result.status !== 0) {
    console.error("Could not start " + code + ". Open " + root + " with --extensionDevelopmentPath=" + extension);
    process.exitCode = 1;
  }
}
