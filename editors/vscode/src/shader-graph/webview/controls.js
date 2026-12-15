"use strict";

const { make } = require("./inspector");
const { families, checked, rgb, recolor, binding, textureBinding } = require("./values");

function button(label, action, primary = false) {
  const b = make("button", label, primary ? "primary" : "");
  b.onclick = action;
  return b;
}

function field(label, value) {
  const input = make("input");
  input.setAttribute("aria-label", label);
  input.value = value;
  input.spellcheck = false;
  return input;
}

function resize() {
  const grip = document.getElementById("panel-grip");
  const main = document.querySelector("main");
  const narrow = matchMedia("(max-width: 670px)");
  function measure() {
    const { width, height } = grip.parentNode.getBoundingClientRect();
    const size = narrow.matches ? height : width;
    grip.setAttribute("aria-orientation", narrow.matches ? "horizontal" : "vertical");
    grip.setAttribute("aria-valuenow", Math.round(100 * size / (narrow.matches ? main.clientHeight : main.clientWidth)) || 0);
    return size;
  }
  function change(value) {
    const horizontal = narrow.matches;
    const max = horizontal ? main.clientHeight * 0.75 : main.clientWidth * 0.6;
    main.style.setProperty(horizontal ? "--panel-height" : "--panel-width", Math.max(horizontal ? 100 : 220, Math.min(value, max)) + "px");
  }
  new ResizeObserver(measure).observe(grip.parentNode);
  grip.onpointerdown = event => grip.setPointerCapture(event.pointerId);
  grip.onpointermove = event => {
    if (!grip.hasPointerCapture(event.pointerId)) return;
    const box = main.getBoundingClientRect();
    change(narrow.matches ? box.bottom - event.clientY : box.right - event.clientX);
  };
  grip.onkeydown = event => {
    const keys = narrow.matches ? ["ArrowUp", "ArrowDown"] : ["ArrowLeft", "ArrowRight"];
    if (!keys.includes(event.key)) return;
    event.preventDefault();
    event.stopPropagation();
    change(measure() + (event.key === keys[0] ? 24 : -24));
  };
}

function createControls(graph, send, report, reveal, sample) {
  resize();
  const body = document.getElementById("controls-body");
  const inspector = document.getElementById("inspector-body");
  const tab = document.getElementById("controls-tab");
  const inspect = document.getElementById("inspect-tab");
  const dialog = document.getElementById("parameter-dialog");
  const edits = require("./control-edits").controlEdits(graph, send, report);
  let request = 0;
  let current;
  let query = "";
  const close = () => { request++; dialog.close(); };
  function open(title, ...children) {
    dialog.replaceChildren(make("h2", title), ...children);
    if (!dialog.open) dialog.showModal();
  }
  const footer = (...buttons) => {
    const actions = make("div", undefined, "controls");
    actions.append(button("Cancel", close), ...buttons);
    return actions;
  };
  function edit(kind, node) {
    const creating = kind === "declare";
    const demote = kind === "demote";
    const title = { declare: "New parameter", expose: "Expose as extern", rename: "Rename binding", demote: "Demote to value" }[kind];
    const name = field("Uniform name", node?.uniform?.name || (node?.wire?.name ? node.wire.name + "Uniform" : "gain"));
    const family = make("select");
    family.setAttribute("aria-label", "Parameter type");
    families.forEach(([label], i) => family.add(new Option(label, i)));
    family.onchange = () => { name.value = families[family.selectedIndex][2]; };
    const ty = node?.control.ty;
    const fields = [];
    const row = make("div", undefined, "value-fields");
    if (demote) {
      const labels = ty.startsWith("vec") ? [..."XYZW".slice(0, Number(ty.at(-1)))] : ["Value"];
      for (const label of labels) {
        const input = field(label, "");
        input.placeholder = ty === "bool" ? "true / false" : label;
        fields.push(input);
        row.append(input);
      }
    }
    const error = make("p", "", "parameter-error");
    const preview = () => {
      const [label, type] = families[family.selectedIndex];
      const parameter = { kind, name: name.value.trim(), ty: ty || type };
      try {
        if (demote) parameter.values = fields.map(input => ty === "bool" ? input.value.trim() : checked(input.value));
      } catch (e) { error.textContent = e.message; return; }
      current = { title, node, parameter, label: creating ? label : undefined };
      send("parameter", { id: node?.id, parameter, request: ++request });
    };
    open(title, ...(creating ? [family] : []), demote ? row : name, error, footer(button("Preview", preview, true)));
    if (!demote) name.select();
  }
  function review(data) {
    const { title, node, parameter: { kind, name, ty }, label } = current;
    const warning = node?.uniform
      ? "Update game-side Shader:send and sendColor calls for “" + node.uniform.name + "”. Dynamic and indirect uses may be missing."
      : "Runtime uniform · GLSL does not initialize this value. Send it from your game before drawing.";
    const details = [make("p", warning)];
    if (data.sites.length) details.push(make("pre", data.sites.join("\n")));
    if (kind !== "demote") details.push(make("pre", binding(name, ty, node?.control.tokens, label)));
    open(title, ...details, make("h3", "Before"), make("pre", data.oldText || "∅"),
      make("h3", "After"), make("pre", data.newText || "∅"),
      footer(button("Apply to GLSL", () => {
        close();
        send("confirmParameter", { token: data.token, documentVersion: data.documentVersion });
      }, true)));
  }
  function textures(name) {
    current = { name };
    open("Project textures", make("p", "Finding project images…"), footer());
    send("textures", { request: ++request });
  }
  function showTextures({ choices, path }) {
    const { name } = current;
    if (!choices.length) {
      open("Project textures", make("p", path ? "Image is missing. Refresh the project list." : "No project images found."),
        footer(button("Refresh", () => textures(name))));
      return;
    }
    if (path) {
      open("Game binding", make("p", "Use this snippet in your game. No asset path is saved in the shader."),
        make("pre", textureBinding(name, path)), button("Done", close, true));
      return;
    }
    const list = make("select");
    list.setAttribute("aria-label", "Project image");
    for (const choice of choices) list.add(new Option(choice, choice));
    open("Project textures", list, footer(button("Show binding", () => send("textures", { request: ++request, path: list.value }), true)));
  }
  function runtime(section, node) {
    const { name } = node.uniform;
    const { uses, ty } = node.control;
    const actions = make("div", undefined, "controls");
    actions.append(button("Show card", () => reveal(node)), button("Rename", () => edit("rename", node)));
    if (ty === "Image") {
      actions.append(button(/noise/i.test(name) ? "Choose noise" : "Choose image", () => textures(name)),
        button("Sample at UV", () => sample(node)));
    } else actions.append(button("Demote", () => edit("demote", node)));
    section.append(make("pre", binding(name, ty, [], "Runtime")), actions);
    if (uses.length) {
      const jumps = make("div", undefined, "controls");
      jumps.append(make("span", "Uses"));
      for (const i of uses) {
        const use = graph.nodes[i];
        jumps.append(button("L" + (use.range.start.line + 1) + "·" + (use.range.start.character + 1), () => send("source", { id: use.id })));
      }
      section.append(jumps);
    }
  }
  function literals(section, node) {
    const { tokens, ty, exposable } = node.control;
    const version = graph.documentVersion;
    const set = values => {
      if (version === graph.documentVersion) edits.set(node, values);
    };
    const row = make("div", undefined, "value-fields");
    if (ty === "bool") {
      const toggle = make("select");
      toggle.setAttribute("aria-label", "Boolean");
      toggle.add(new Option("true")); toggle.add(new Option("false"));
      toggle.value = tokens[0];
      toggle.onchange = () => set([toggle.value]);
      row.append(toggle);
    } else tokens.forEach((token, i) => {
      const caption = tokens.length === 1 ? "Value" : ["X", "Y", "Z", "W / A"][i];
      const label = make("label", caption);
      const input = field(caption, token);
      input.dataset.component = node.control.node + "-" + i;
      input.oninput = () => { input.dataset.typing = "true"; };
      if (node.recipe?.step) {
        input.type = "number";
        Object.assign(input, { min: node.recipe.min, max: node.recipe.max, step: node.recipe.step });
      }
      input.onkeydown = e => {
        if (e.key === "Escape") input.value = token;
        if (["Escape", "Enter"].includes(e.key)) input.blur();
      };
      // A field restored mid-keystroke has a programmatic value. Commit
      // on blur too, since the browser may no longer emit a change event.
      input.onblur = () => {
        if (input.dataset.typing) input.onchange();
      };
      input.onchange = () => {
        delete input.dataset.typing;
        if (input.value === token) return;
        try { set(tokens.map((_, j) => i === j ? checked(input.value, node.recipe) : null)); }
        catch (error) { input.value = token; report(error.message); }
      };
      label.append(input);
      row.append(label);
    });
    section.append(row);
    const actions = make("div", undefined, "controls");
    if (tokens.length >= 3) {
      const color = field("RGB", rgb(tokens));
      color.type = "color";
      color.onchange = () => set(recolor(tokens, color.value));
      actions.append(color, make("span", "RGB"));
    }
    if (ty === "float" && [0, 1].includes(Number(tokens[0]))) {
      actions.append(button("Mask " + Number(tokens[0]), () => set([Number(tokens[0]) ? "0.0" : "1.0"])));
    }
    if (node.recipe) actions.append(button("Reset " + node.recipe.reset, () => set([node.recipe.reset])));
    if (exposable) actions.append(button("Expose as extern", () => edit("expose", node)));
    if (actions.childElementCount) section.append(actions);
  }
  function draw() {
    if (body.hidden) return;
    const search = field("Filter controls", query);
    search.type = "search";
    search.placeholder = "Filter values or bindings";
    const list = make("div");
    const header = make("div", undefined, "control-tools");
    header.append(search, button("+ Parameter", () => edit("declare"), true));
    const render = () => {
      query = search.value;
      list.replaceChildren();
      const matches = text => text.toLowerCase().includes(query.trim().toLowerCase());
      const sprite = graph.nodes.find(n => n.function?.name === "effect" && n.function.inputTypes[1] === "Image");
      if (sprite && matches("sprite image")) {
        const row = make("div", undefined, "control-tools");
        row.append(make("strong", "Sprite · Image"), button("Choose sprite", () => textures()));
        list.append(row);
      }
      const rows = graph.nodes.filter(n => n.control).sort((a,b) => Number(!!b.uniform) - Number(!!a.uniform) || Number(!!b.recipe) - Number(!!a.recipe));
      let count = 0;
      for (const node of rows) {
        const { ty } = node.control;
        const line = "L" + (node.range.start.line + 1);
        const label = node.uniform?.name || node.recipe?.label || node.wire?.name || node.label;
        if (!matches([label, ty, line, node.uniform ? "runtime" : "literal"].join(" "))) continue;
        if (++count > 100) { list.append(make("p", "Filter by name, value or line to see more.")); break; }
        const section = make("section");
        section.dataset.parameter = label;
        const head = make("div", undefined, "value-title");
        head.append(make("strong", label), button(line, () => send("source", { id: node.id })));
        section.append(head, make("small", (node.uniform ? "Runtime" : "GLSL") + " · " + ty));
        if (node.uniform) runtime(section, node);
        else literals(section, node);
        list.append(section);
      }
      if (!list.childElementCount) list.append(make("p", "No matching controls."));
    };
    search.oninput = render;
    render();
    body.replaceChildren(header, list);
  }
  function show(active) {
    body.hidden = !active;
    inspector.hidden = active;
    tab.setAttribute("aria-pressed", String(active));
    inspect.setAttribute("aria-pressed", String(!active));
    if (active) draw();
    else body.replaceChildren();
  }
  dialog.oncancel = () => { request++; };
  tab.onclick = () => show(true);
  inspect.onclick = () => show(false);
  return {
    show, edit,
    pending() {
      if (dialog.open) close();
      body.inert = !edits.pending;
    },
    refresh() {
      const waiting = edits.pending;
      const acknowledged = edits.refresh();
      const active = document.activeElement;
      const focused = body.contains(active);
      if (!body.inert && focused && (!waiting || (!acknowledged && edits.pending))) return;
      const scroll = body.scrollTop;
      const component = acknowledged && focused && active.dataset.component;
      const typing = component && active.dataset.typing;
      const selection = component && [active.selectionStart, active.selectionEnd, active.selectionDirection];
      body.inert = false;
      draw();
      body.scrollTop = scroll;
      if (!component) return;
      const field = body.querySelector('[data-component="' + component + '"]');
      if (!field) return;
      if (typing) {
        field.value = active.value;
        field.dataset.typing = "true";
      }
      field.focus({ preventScroll: true });
      if (selection[0] != null) field.setSelectionRange(...selection);
    },
    receive(data) {
      if (data.type === "status" && edits.failed(data.request)) {
        draw();
        return;
      }
      if (data.request !== request || !dialog.open || data.documentVersion !== graph.documentVersion) return;
      if (data.type === "textures") showTextures(data);
      else if (data.type === "parameterPreview") review(data);
      else {
        const error = dialog.querySelector(".parameter-error");
        if (error) error.textContent = data.text;
      }
    },
  };
}

module.exports = { createControls };
