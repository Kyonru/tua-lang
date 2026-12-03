// Offline, build-only adapter. The project's lockfile pins the parser and exporter.
import { readFile, realpath, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import path from 'node:path';
import { pathToFileURL } from 'node:url';

const [source, destination] = process.argv.slice(2);
const root = process.env.TUA_ASSET_PIPELINE_PROJECT_ROOT;
const files = new Set(await Promise.all(JSON.parse(process.env.TUA_ASSET_PIPELINE_INPUTS).map(p => realpath(p))));
const requireProject = createRequire(path.join(root, 'package.json'));
const threePath = name => pathToFileURL(requireProject.resolve(name)).href;
const lockPath = await realpath(path.join(root, 'package-lock.json'));
if (!files.has(lockPath)) throw Error('declare package-lock.json in the FBX pipeline inputs');
const lock = JSON.parse(await readFile(lockPath, 'utf8'));
const pinned = lock.packages?.['node_modules/three'];
const pkg = JSON.parse(await readFile(path.resolve(requireProject.resolve('three'), '../../package.json'), 'utf8'));
if (pkg.version !== '0.185.1' || pinned?.version !== pkg.version || !pinned.integrity) {
  throw Error('the FBX preview requires a locked three@0.185.1 installation');
}
const { Group, Loader, LoadingManager, MeshStandardMaterial, Texture } = await import(
  new URL('three.module.js', threePath('three')).href
);
const { FBXLoader } = await import(threePath('three/addons/loaders/FBXLoader.js'));
const { GLTFExporter } = await import(threePath('three/addons/exporters/GLTFExporter.js'));

// The exporter only needs FileReader for its in-memory geometry buffer.
// Preserve compressed source texture bytes; flip UVs once in the geometry.
globalThis.window = globalThis;
globalThis.FileReader = class {
  async readAsDataURL(blob) {
    this.result = 'data:application/octet-stream;base64,' + Buffer.from(await blob.arrayBuffer()).toString('base64');
    this.onloadend();
  }
};
const manager = new LoadingManager();
const loader = new Loader(manager);
loader.load = uri => {
  const texture = new Texture();
  texture.userData.sourceURI = uri;
  return texture;
};
manager.addHandler(/.*/, loader);
const bytes = await readFile(source);
const messages = [];
const warn = console.warn;
console.warn = (...args) => messages.push(args.join(' '));
const scene = new FBXLoader(manager).parse(bytes.buffer.slice(bytes.byteOffset, bytes.byteOffset + bytes.byteLength), '');
console.warn = warn;
for (const msg of messages) {
  if (!msg.includes('Z-UP coordinate system')) throw Error(msg);
}
// The loader can unwrap a single root and discard its global units metadata.
function centimetersPerUnit(data) {
  if (!data.subarray(0, 18).equals(Buffer.from('Kaydara FBX Binary'))) {
    const globals = data.toString('utf8').match(/^GlobalSettings:\s*\{([\s\S]*?)^\}/m)?.[1] ?? '';
    const record = globals.match(/^\s*P:\s*"UnitScaleFactor"[^\n]*,\s*([-+\d.eE]+)\s*$/m);
    return record ? Number(record[1]) : 1;
  }
  const wide = data.readUInt32LE(23) >= 7500;
  const width = wide ? 8 : 4;
  const uint = offset => wide ? Number(data.readBigUInt64LE(offset)) : data.readUInt32LE(offset);
  function children(start, end, visit) {
    while (start + 3 * width + 1 <= end) {
      const next = uint(start);
      if (!next) break;
      const nameLength = data[start + 3 * width];
      const nameStart = start + 3 * width + 1;
      const props = nameStart + nameLength;
      const child = props + uint(start + 2 * width);
      if (!(props <= child && child <= next && next <= end && next > start)) throw Error('invalid FBX record');
      const found = visit(data.toString('utf8', nameStart, props), props, child, next);
      if (found !== undefined) return found;
      start = next;
    }
  }
  return children(27, data.length, (name, _, child, end) => {
    if (name !== 'GlobalSettings') return;
    return children(child, end, (name, _, child, end) => {
      if (name !== 'Properties70') return;
      return children(child, end, (name, offset, limit) => {
        if (name !== 'P') return;
        for (let i = 0; i < 4; i++) {
          if (data[offset] !== 83) return;
          const size = data.readUInt32LE(offset + 1);
          const start = offset + 5;
          offset = start + size;
          if (offset > limit) throw Error('invalid FBX property');
          if (i === 0 && data.toString('utf8', start, offset) !== 'UnitScaleFactor') return;
        }
        if (data[offset] === 68) return data.readDoubleLE(offset + 1);
        if (data[offset] === 70) return data.readFloatLE(offset + 1);
        throw Error('unsupported FBX unit property');
      });
    });
  }) ?? 1;
}
const unit = centimetersPerUnit(bytes) / 100;
if (!(Number.isFinite(unit) && unit > 0)) throw Error('invalid FBX unit scale');
const wrapper = new Group();
wrapper.scale.setScalar(unit);
wrapper.add(scene);

const converted = new Map();
const sources = [];
function material(mat) {
  if (converted.has(mat)) return converted.get(mat);
  if (!mat.map?.userData.sourceURI) throw Error(mat.name + ': expected a diffuse PNG or JPEG');
  if (mat.opacity !== 1 || mat.alphaMap) throw Error(mat.name + ': unsupported translucent material');
  if (mat.map.offset.lengthSq() || mat.map.repeat.x !== 1 || mat.map.repeat.y !== 1 || mat.map.rotation) {
    throw Error(mat.name + ': unsupported texture transform');
  }
  const next = new MeshStandardMaterial({ color: mat.color });
  next.name = 'material_' + sources.length;
  sources.push(mat.map);
  converted.set(mat, next);
  return next;
}
const geometry = new Set();
scene.traverse(node => {
  if (!node.isMesh) return;
  node.material = Array.isArray(node.material) ? node.material.map(material) : material(node.material);
  if (geometry.has(node.geometry)) return;
  geometry.add(node.geometry);
  const uv = node.geometry.attributes.uv;
  if (!uv) throw Error(node.name + ': missing UV coordinates');
  for (let i = 0; i < uv.count; i++) uv.setY(i, 1 - uv.getY(i));
});
const exportWarnings = [];
console.warn = (...args) => exportWarnings.push(args.join(' '));
const document = await new GLTFExporter().parseAsync(wrapper, {
  animations: scene.animations, onlyVisible: false, trs: true,
});
console.warn = warn;
if (exportWarnings.length) throw Error(exportWarnings.join('\n'));
for (const [i, clip] of scene.animations.entries()) {
  const exported = document.animations?.[i];
  if (exported?.name !== clip.name || exported.channels.length !== clip.tracks.length) {
    throw Error(clip.name + ': FBX animation channels changed during conversion');
  }
}
if ((document.animations?.length ?? 0) !== scene.animations.length) throw Error('FBX clip count changed');
document.images = [];
document.textures = [];
document.samplers = [];
for (const mat of document.materials) {
  const texture = sources[Number(mat.name.slice('material_'.length))];
  const uri = texture.userData.sourceURI;
  let image;
  if (/^(blob:|data:)/.test(uri)) {
    image = Buffer.from(await (await fetch(uri)).arrayBuffer());
  } else {
    const file = await realpath(path.resolve(path.dirname(source), uri));
    if (!files.has(file)) throw Error('undeclared FBX texture: ' + uri);
    image = await readFile(file);
  }
  const mime = image.subarray(0, 8).equals(Buffer.from([137,80,78,71,13,10,26,10])) ? 'image/png'
    : image[0] === 255 && image[1] === 216 ? 'image/jpeg' : null;
  if (!mime) throw Error('expected a PNG or JPEG diffuse texture');
  const index = document.images.length;
  document.images.push({ uri: 'data:' + mime + ';base64,' + image.toString('base64') });
  const wraps = new Map([[1000,10497],[1001,33071],[1002,33648]]);
  document.samplers.push({ wrapS: wraps.get(texture.wrapS), wrapT: wraps.get(texture.wrapT) });
  document.textures.push({ source: index, sampler: index });
  mat.pbrMetallicRoughness.baseColorTexture = { index };
}
await writeFile(destination, JSON.stringify(document));
