"use strict";

// Project images for previews: the custom sprite and Image inputs. The host
// lists and reads files under the project's source folder; images decode
// like LÖVE's newImage, with straight alpha and no color conversion.

function decode(data, mime) {
  const binary = atob(data);
  const bytes = new Uint8Array(binary.length);
  for (let i = 0; i < binary.length; i++) bytes[i] = binary.charCodeAt(i);
  return createImageBitmap(new Blob([bytes], { type: mime }), { premultiplyAlpha: "none", colorSpaceConversion: "none" });
}

function createImages(send, onChange) {
  // path → { loading } | { bitmap } | { missing } | { error }
  const cache = new Map();
  const waiting = new Map();
  let request = 0;

  // The project's image paths, relative to the source folder.
  function list() {
    const id = ++request;
    send("previewImages", { request: id });
    return new Promise(resolve => waiting.set(id, resolve));
  }

  function get(path) {
    if (!path) return undefined;
    if (!cache.has(path)) {
      cache.set(path, { loading: true });
      send("previewImages", { request: ++request, path });
    }
    return cache.get(path);
  }

  async function receive(data) {
    const resolve = waiting.get(data.request);
    if (resolve) {
      waiting.delete(data.request);
      resolve(data.choices || []);
      return;
    }
    if (typeof data.path !== "string") return;
    let entry;
    if (data.missing) entry = { missing: true };
    else if (data.error) entry = { error: data.error };
    else {
      try {
        entry = { bitmap: await decode(data.data, data.mime) };
      } catch {
        entry = { error: "This image could not be decoded." };
      }
    }
    cache.set(data.path, entry);
    onChange();
  }

  // Forget a path so the next get() reads it again, for example after a
  // missing image was added to the project.
  function forget(path) {
    cache.delete(path);
  }

  return { list, get, receive, forget };
}

// A one-line explanation of what an Image input draws.
function imageStatus(path, entry, sample) {
  if (!path && sample) return "Sample " + sample.name + " · LÖVE draws white until sent";
  if (!path) return "White · LÖVE's default for an unsent image";
  if (!entry || entry.loading) return "Loading " + path + "…";
  if (entry.missing) return "Missing: " + path + " · using white";
  if (entry.error) return entry.error + " · using white";
  return "Test set · " + path;
}

module.exports = { createImages, imageStatus };
