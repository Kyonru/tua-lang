"use strict";

// Executed in the dialogue webview with compiler-provided field facts. JSON
// records are edited as data. Tua validates the completed source proposal.
function createPayloadEditor(input, onChange) {
  const container = document.createElement("div");
  container.className = "dialogue-payload-editor";
  const title = document.createElement("strong");
  title.className = "dialogue-payload-title";
  title.textContent = "Payload";
  const fields = document.createElement("div");
  fields.className = "dialogue-payload-fields";
  const heading = document.createElement("div");
  heading.className = "dialogue-payload-heading";
  const modes = document.createElement("div");
  modes.className = "dialogue-payload-modes";
  modes.setAttribute("role", "group");
  modes.setAttribute("aria-label", "Payload editor mode");
  const fieldsButton = button("Fields", () => setMode("fields"));
  const jsonButton = button("JSON", () => setMode("json", true));
  modes.append(fieldsButton, jsonButton);
  heading.append(title, modes);
  const advanced = document.createElement("div");
  advanced.className = "dialogue-payload-json";
  advanced.hidden = true;
  const label = input.closest("label") || document.createElement("label");
  if (!input.hasAttribute("aria-label")) input.setAttribute("aria-label", "Payload JSON");
  label.replaceWith(container);
  advanced.append(input);
  const issue = document.createElement("p");
  issue.className = "writing-presentation-issue";
  issue.setAttribute("role", "status");
  container.append(heading, issue, fields, advanced);
  let contract;
  let current;
  let mode = "fields";
  const invalidInputs = new Set();
  const controls = new Map();

  function parse() {
    try {
      if (new TextEncoder().encode(input.value).length > 8192) throw new Error("Payload exceeds 8192 bytes.");
      const payload = JSON.parse(input.value, (_key, value) => {
        if (value === null) throw new Error("Omit optional fields instead of using null.");
        if (typeof value === "number" && !Number.isFinite(value)) throw new Error("Payload numbers must be finite.");
        return value;
      });
      if (!payload || typeof payload !== "object" || Array.isArray(payload)) throw new Error("Enter a JSON record.");
      // A JSON parser normally keeps the last occurrence of duplicate keys.
      // Catch that case before rebuilding the form from the parsed object.
      const tokens = input.value.match(/"(?:\\.|[^"\\])*"|[{}\[\]:]/g) || [];
      const stack = [];
      for (let index = 0; index < tokens.length; index++) {
        const token = tokens[index];
        if (token === "{") stack.push(new Set());
        else if (token === "[") stack.push(null);
        else if (token === "}" || token === "]") stack.pop();
        else if (token.startsWith('"') && tokens[index + 1] === ":") {
          const keys = stack.at(-1);
          const key = JSON.parse(token);
          if (keys?.has(key)) throw new Error("Duplicate JSON key: " + key);
          keys?.add(key);
        }
      }
      return { payload, problem: "" };
    } catch (error) {
      return { payload: undefined, problem: String(error.message || error) };
    }
  }
  function report() {
    const result = parse();
    const problems = result.payload ? fieldProblems(result.payload) : [];
    const invalid = result.problem || [...invalidInputs].map(path => "Enter a valid number for " + path + ".")[0];
    const problem = invalid || problems[0]?.message || "";
    const message = problems.length > 1 && !invalid
      ? problem + " (" + (problems.length - 1) + " more)" : problem;
    if (issue.textContent !== message) issue.textContent = message;
    issue.classList.toggle("is-incomplete", !invalid && problems.every(item => item.missing));
    jsonButton.disabled = invalidInputs.size > 0;
    input.setAttribute("aria-invalid", String(!!problem));
    for (const [path, control] of controls) {
      control.setAttribute("aria-invalid", String(invalidInputs.has(path) || problems.some(item => item.path === path && !item.missing)));
    }
    return problem;
  }
  function button(text, handler) {
    const item = document.createElement("button");
    item.type = "button";
    item.textContent = text;
    item.onclick = handler;
    return item;
  }
  function option(value, title = value) {
    const item = document.createElement("option");
    item.value = value;
    item.textContent = title;
    return item;
  }
  const safePath = path => path.split(".").every(key => /^[A-Za-z_][A-Za-z0-9_]*$/.test(key) && !["__proto__", "prototype", "constructor"].includes(key));
  function formValue(path, payload = current) {
    return path.split(".").reduce((value, key) => value && typeof value === "object" && !Array.isArray(value) && Object.hasOwn(value, key) ? value[key] : undefined, payload);
  }
  function fieldProblems(payload) {
    const problems = [];
    const available = contract?.fields || [];
    for (const field of available) {
      if (!safePath(field.path)) continue;
      if (field.path.includes(".")) {
        const parent = formValue(field.path.slice(0, field.path.lastIndexOf(".")), payload);
        if (!parent || typeof parent !== "object" || Array.isArray(parent)) continue;
      }
      const value = formValue(field.path, payload);
      if (value === undefined) {
        if (!field.optional) problems.push({ path: field.path, message: "Complete required field " + field.path + ".", missing: true });
        continue;
      }
      const choices = enumValues(field.type);
      const record = !field.scalar && available.some(child => child.path.startsWith(field.path + "."));
      if (record && (typeof value !== "object" || Array.isArray(value))) {
        problems.push({ path: field.path, message: "Enter a JSON record for " + field.path + "." });
        continue;
      }
      const invalid = choices ? !choices.includes(value) : ["number", "string", "boolean"].includes(field.type) && typeof value !== field.type;
      if (invalid) problems.push({ path: field.path, message: "Check the value of " + field.path + " (" + field.type + ")." });
    }
    return problems;
  }
  function assign(path, value) {
    const parts = path.split(".");
    const key = parts.pop();
    let parent = current;
    for (const part of parts) {
      const existing = Object.hasOwn(parent, part) ? parent[part] : undefined;
      if (!existing || typeof existing !== "object" || Array.isArray(existing)) {
        // Clearing an absent field must not create an empty record.
        if (value === undefined) return;
        parent[part] = {};
      }
      parent = parent[part];
    }
    if (value === undefined) delete parent[key];
    else parent[key] = value;
    input.value = JSON.stringify(current, null, 2);
    report();
    onChange();
  }
  function enumValues(type) {
    const matches = type.match(/"(?:\\.|[^"\\])*"/g);
    if (!matches?.length || type.replace(/"(?:\\.|[^"\\])*"/g, "").replace(/[|\s]/g, "")) return undefined;
    try { return matches.map(value => JSON.parse(value)); } catch { return undefined; }
  }
  function setMode(next, focus = false) {
    if (mode === next) {
      if (focus && next === "json") input.focus();
      return;
    }
    mode = next;
    render();
    if (focus && next === "json") input.focus();
  }
  function render() {
    const result = parse();
    current = result.payload;
    invalidInputs.clear();
    controls.clear();
    fields.replaceChildren();
    fields.hidden = mode === "json";
    advanced.hidden = mode !== "json";
    fieldsButton.setAttribute("aria-pressed", String(mode === "fields"));
    jsonButton.setAttribute("aria-pressed", String(mode === "json"));
    if (mode === "json") { report(); return; }
    if (!current) {
      const hint = document.createElement("p");
      hint.className = "meta";
      hint.textContent = "Repair the JSON draft to edit its fields.";
      fields.append(hint, button("Open JSON", () => setMode("json", true)));
      report();
      return;
    }
    const available = contract?.fields || [];
    const byPath = new Map(available.map(field => [field.path, field]));
    const children = new Map();
    let unsupported = false;
    for (const field of available) {
      const parent = field.path.includes(".") ? field.path.slice(0, field.path.lastIndexOf(".")) : "";
      if (!safePath(field.path) || (parent && (!byPath.has(parent) || byPath.get(parent).scalar))) {
        unsupported = true;
        continue;
      }
      const siblings = children.get(parent) || [];
      siblings.push(field);
      children.set(parent, siblings);
    }
    function renderField(field, target) {
      const path = field.path;
      const key = path.split(".").at(-1);
      const nested = children.get(path);
      const value = formValue(path);
      const row = document.createElement("div");
      row.className = "dialogue-payload-row";
      if (nested?.length) {
        const detail = document.createElement("details");
        detail.className = "dialogue-payload-record";
        const heading = document.createElement("summary");
        heading.textContent = key;
        const type = document.createElement("small");
        type.className = "meta";
        type.textContent = field.optional ? "Optional record" : "Record";
        heading.append(type);
        const content = document.createElement("div");
        content.className = "dialogue-payload-fields";
        detail.open = value !== undefined || !field.optional;
        detail.append(heading, content);
        if (value === undefined && field.optional) content.append(button("Include record", () => { assign(path, {}); render(); }));
        else {
          for (const child of nested) renderField(child, content);
          if (field.optional) content.append(button("Omit record", () => { assign(path, undefined); render(); }));
        }
        row.append(detail);
      } else {
        const heading = document.createElement("span");
        heading.className = "dialogue-payload-field-label";
        heading.textContent = key;
        const type = document.createElement("small");
        type.className = "meta";
        type.textContent = field.type + (field.optional ? " · optional" : " · required");
        heading.append(type);
        const choices = enumValues(field.type);
        let control;
        if (field.type === "boolean" || choices) {
          control = document.createElement("select");
          control.append(option("", field.optional ? "Omitted" : "Choose a value…"));
          for (const item of choices || ["true", "false"]) control.append(option(field.type === "boolean" ? item : JSON.stringify(item), item));
          control.value = value === undefined ? "" : field.type === "boolean" ? String(value) : JSON.stringify(value);
          control.oninput = () => {
            if (!control.value) assign(path, undefined);
            else assign(path, field.type === "boolean" ? control.value === "true" : JSON.parse(control.value));
          };
        } else if (["number", "string"].includes(field.type)) {
          control = document.createElement("input");
          control.type = field.type === "number" ? "number" : "text";
          if (field.type === "number") control.step = "any";
          control.placeholder = value === undefined ? (field.optional ? "Omitted" : "Enter value") : "";
          control.value = value ?? "";
          control.oninput = () => {
            if (field.type === "number") {
              if (control.validity.badInput) {
                invalidInputs.add(path);
                report();
                onChange();
                return;
              }
              invalidInputs.delete(path);
              assign(path, Number.isFinite(control.valueAsNumber) ? control.valueAsNumber : undefined);
            } else assign(path, control.value);
          };
        }
        if (control) {
          const fieldLabel = document.createElement("label");
          control.setAttribute("aria-label", "Payload " + path);
          fieldLabel.append(heading, control);
          row.append(fieldLabel);
          controls.set(path, control);
          if (field.optional) {
            row.classList.add("is-optional");
            const omit = button("Omit", () => {
              invalidInputs.delete(path);
              assign(path, undefined);
              render();
              controls.get(path)?.focus();
            });
            omit.setAttribute("aria-label", "Omit payload " + path);
            omit.disabled = value === undefined;
            control.addEventListener("input", () => { omit.disabled = formValue(path) === undefined; });
            row.append(omit);
          }
        } else {
          const preview = document.createElement("button");
          preview.type = "button";
          preview.className = "dialogue-payload-value";
          preview.textContent = value === undefined ? "Set in JSON…" : JSON.stringify(value);
          preview.setAttribute("aria-label", "Edit payload " + path + " in JSON");
          preview.onclick = () => setMode("json", true);
          row.append(heading, preview);
        }
      }
      target.append(row);
    }
    for (const field of children.get("") || []) renderField(field, fields);
    if (!available.length || unsupported || Object.keys(current).some(key => !(children.get("") || []).some(field => field.path === key))) {
      const hint = document.createElement("p");
      hint.className = "meta";
      hint.textContent = !available.length ? "No declared fields. Edit the JSON record if needed." : "Use JSON to edit additional or complex values.";
      fields.append(hint);
    }
    report();
  }
  input.addEventListener("input", () => {
    if (mode !== "json") setMode("json");
    report();
    onChange();
  });
  return {
    element: container,
    setContract(next, force = false) {
      if (!force && next === contract) return;
      const changed = next !== contract;
      contract = next;
      if (changed && parse().payload) mode = "fields";
      if (!parse().payload) mode = "json";
      render();
    },
    problem: report,
    showJson() { setMode("json", true); },
  };
}

module.exports = { createPayloadEditor };
