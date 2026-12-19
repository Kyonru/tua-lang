"use strict";

const { controlGroups, filterGroups, useContext } = require("./control-groups");
const { make } = require("./inspector");
const { families, checked, liveNumber, rgb, recolor, binding, textureBinding } = require("./values");
const { beginScrub, scrubbable } = require("./preview/scrub");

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

function createControls(graph, send, report, reveal, sample, followStage, selectWire, live) {
  // The focused field when the panel became inert during an edit.
  let held;
  resize();
  const body = document.getElementById("controls-body");
  // An inert panel loses focus at the browser's next rendering update, after
  // Tab may already have moved it. Remember that field for the refresh.
  body.addEventListener("focusout", event => {
    if (body.inert && !event.relatedTarget) held = event.target;
  });
  const inspector = document.getElementById("inspector-body");
  const tab = document.getElementById("controls-tab");
  const inspect = document.getElementById("inspect-tab");
  const dialog = document.getElementById("parameter-dialog");
  const edits = require("./control-edits").controlEdits(graph, send, report);
  let request = 0;
  let current;
  let query = "";
  let savedScroll = 0;
  let unfilteredScroll = 0;
  const folded = new Set();
  const expanded = new Set();
  const pages = new Map();
  const close = () => { request++; dialog.close(); };
  function open(title, ...children) {
    dialog.replaceChildren(make("h2", title), ...children);
    // The dialog lives in the side panel. A canvas gesture or keyboard mark can
    // open it while that panel is closed, where a modal would block the canvas
    // without being visible or focusable.
    // Show it for the dialog and close it again afterwards.
    const panel = dialog.parentElement;
    if (panel?.hidden && !dialog.open) {
      panel.hidden = false;
      document.getElementById("details")?.setAttribute("aria-pressed", "true");
      dialog.addEventListener("close", () => {
        panel.hidden = true;
        document.getElementById("details")?.setAttribute("aria-pressed", "false");
      }, { once: true });
    }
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
    const local = node?.wire?.name;
    const name = field("Uniform name", node?.uniform?.name || (local ? local + "Uniform" : "gain"));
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
  function passValue(wire, direct = false) {
    // Editing endpoints supersedes any in-flight direct preview.
    if (wire && !direct) request++;
    const { sources, inputs } = graph.stageLink;
    const { reusableVaryings } = require("./varyings");
    const from = make("select");
    const to = make("select");
    const mode = make("select");
    const modeLabel = make("h3", "Varying");
    mode.setAttribute("aria-label", "Varying mode");
    const used = new Set(graph.nodes.filter(n => n.kind === "identifier").map(n => n.label));
    const baseByType = { float: "meshValue", vec2: "meshUV", vec3: "meshVec3", vec4: "meshVec4" };
    const base = baseByType[wire?.type] || "meshUV";
    let suggestion = base;
    for (let i = 2; used.has(suggestion); i++) suggestion = base + i;
    const name = field("Varying name", wire?.name ?? suggestion);
    const nameLabel = make("h3", "Varying name");
    const error = make("p", "", "parameter-error");
    from.setAttribute("aria-label", "Vertex value");
    to.setAttribute("aria-label", "Pixel input");
    const accepted = new Set(inputs.map(input => input.ty));
    for (const { expression, ty } of sources) {
      if (accepted.has(ty)) from.add(new Option(expression + " · " + ty, expression));
    }
    function refreshReuse() {
      const source = sources.find(s => s.expression === from.value);
      const matches = source ? reusableVaryings(graph, source.expression, source.ty) : [];
      mode.replaceChildren(new Option("Create new varying", ""));
      for (const row of matches) mode.add(new Option("Reuse existing · " + row.name + " (" + row.reads.length + " read" + (row.reads.length === 1 ? "" : "s") + ")", row.name));
      mode.hidden = modeLabel.hidden = matches.length === 0;
      const reusing = matches.length > 0 && mode.value !== "";
      name.hidden = nameLabel.hidden = reusing;
    }
    function chooseInput() {
      const source = sources.find(s => s.expression === from.value);
      to.replaceChildren();
      for (const { node, ty, local } of inputs) {
        if (ty !== source.ty) continue;
        const target = graph.nodes[node];
        const at = target.range.start;
        const value = graph.sourceText.slice(target.start, target.end);
        const location = "L" + (at.line + 1) + ":" + (at.character + 1);
        to.add(new Option(location + " · " + (local ? local + " = " : "") + value, target.id));
      }
      refreshReuse();
    }
    mode.onchange = () => {
      name.hidden = nameLabel.hidden = mode.value !== "";
    };
    from.onchange = chooseInput;
    if (wire) from.value = wire.expression;
    chooseInput();
    if (wire) to.value = wire.id;
    const preview = () => {
      if (mode.value) {
        const parameter = { kind: "manageVarying", varying: { kind: "reuse", varying: mode.value, input: to.value } };
        const selection = wire && { expression: from.value, id: to.value, name: mode.value };
        current = { title: "Reuse varying " + mode.value, parameter, wire: selection, destination: to.selectedOptions[0].text };
        send("parameter", { id: to.value, parameter, request: ++request });
        return;
      }
      const parameter = { kind: "passVarying", name: name.value.trim(), from: from.value };
      const selection = wire && { expression: from.value, id: to.value, name: parameter.name };
      current = { title: "Pass a value to the pixel shader", parameter, wire: selection, destination: to.selectedOptions[0].text };
      send("parameter", { id: to.value, parameter, request: ++request });
    };
    open("Pass a value to the pixel shader", make("h3", "Vertex value"), from,
      modeLabel, mode, nameLabel, name, make("h3", "Replace one pixel input"), to,
      error, footer(button("Preview", preview, true)));
    if (direct) {
      open("Pass a value to the pixel shader", make("p", "Checking stage connection…"), error,
        footer(button("Edit connection", () => passValue(wire))));
      preview();
    } else if (wire && !name.hidden) name.select();
    else from.focus();
  }
  function manageVarying(kind, row, extra = {}) {
    if (!row) return;
    const ty = row.types[0];
    const error = make("p", "", "parameter-error");
    if (kind === "rename") {
      const name = field("Varying name", row.name);
      const preview = () => {
        const parameter = { kind: "manageVarying", varying: { kind: "rename", varying: row.name, name: name.value.trim() } };
        current = { title: "Rename varying " + row.name, parameter, destination: "All " + row.reads.length + " read(s)" };
        send("parameter", { parameter, request: ++request });
      };
      open("Rename varying " + row.name, name,
        make("p", "Updates the declaration, vertex write(s) and " + row.reads.length + " pixel read(s). Shadowed locals and comments are preserved."),
        error, footer(button("Preview", preview, true)));
      name.select();
      return;
    }
    if (kind === "changeProducer") {
      const select = make("select");
      select.setAttribute("aria-label", "Vertex producer");
      for (const s of graph.stageLink?.sources || []) {
        if (s.ty === ty && s.expression !== row.expression) select.add(new Option(s.expression + " · " + s.ty, s.expression));
      }
      if (!select.length) {
        open("Change producer for " + row.name, make("p", "No other " + ty + " vertex values are available before this write."), footer());
        return;
      }
      const preview = () => {
        const parameter = { kind: "manageVarying", varying: { kind: "changeProducer", varying: row.name, from: select.value } };
        current = { title: "Change producer for " + row.name, parameter, destination: "All " + row.reads.length + " read(s) stay connected" };
        send("parameter", { parameter, request: ++request });
      };
      open("Change producer for " + row.name, make("h3", "New vertex value (" + ty + ")"), select,
        make("p", "Existing pixel reads stay connected to " + row.name + "."),
        error, footer(button("Preview", preview, true)));
      select.focus();
      return;
    }
    if (kind === "replaceRead") {
      const fallback = { float: "0.0", vec2: "vec2(0.0)", vec3: "vec3(0.0)", vec4: "vec4(0.0)" }[ty] || "0.0";
      const input = field("Replacement expression", fallback);
      const hints = make("div", undefined, "controls");
      const options = [fallback];
      if (ty === "vec2") options.push("uv");
      if (ty === "vec4") options.push("color");
      for (const expr of options) {
        if (expr !== fallback || options.length > 1) hints.append(button(expr, () => { input.value = expr; input.focus(); }));
      }
      const preview = () => {
        const parameter = { kind: "manageVarying", varying: { kind: "replaceRead", varying: row.name, read: extra.read, text: input.value.trim() } };
        current = { title: "Replace one pixel read", parameter, destination: "One read of " + row.name };
        send("parameter", { parameter, request: ++request });
      };
      open("Replace one pixel read of " + row.name, make("h3", "Replacement (" + ty + ")"), input, hints,
        make("p", row.reads.length > 1
          ? "Only this read changes. The other " + (row.reads.length - 1) + " read(s) keep using " + row.name + "."
          : "This is the last pixel read. You can remove the unused write and declaration afterward."),
        error, footer(button("Preview", preview, true)));
      input.select();
      return;
    }
    if (kind === "remove") {
      const parameter = { kind: "manageVarying", varying: { kind: "remove", varying: row.name } };
      current = { title: "Remove unused varying " + row.name, parameter, destination: "Unused declaration and write", confirmLabel: "Remove varying" };
      open("Remove unused varying " + row.name + "?", make("p", "Checking that no pixel reads remain…"), error, footer());
      send("parameter", { parameter, request: ++request });
    }
  }
  function addVertexStage() {
    const parameter = { kind: "addVertexStage" };
    current = { title: "Add vertex stage", parameter, destination: "Existing pixel stage unchanged", confirmLabel: "Add vertex stage" };
    open("Add vertex stage", make("p", "Checking shader configuration…"), make("p", "", "parameter-error"), footer());
    send("parameter", { parameter, request: ++request });
  }
  function review(data) {
    const apply = footer(button(current.confirmLabel || "Apply to GLSL", () => {
      close();
      send("confirmParameter", { token: data.token, documentVersion: data.documentVersion });
    }, true));
    if (data.stageChanges) {
      const { declaration, assignment, before, after } = data.stageChanges;
      const { wire } = current;
      if (wire) apply.insertBefore(button("Edit connection", () => passValue(wire)), apply.lastChild);
      open(current.title || "Pass a value to the pixel shader",
        make("h3", "Shared declaration"), make("pre", declaration),
        make("h3", "Vertex · before return"), make("pre", assignment),
        make("h3", "Pixel · " + (current.destination || "")), make("pre", before + " → " + after),
        apply);
      // Replacing the dialog content drops focus. Keep keyboard review on the action.
      apply.lastChild.focus();
      return;
    }
    const { title, node, parameter: { kind, name, ty }, label } = current;
    const warning = node?.uniform
      ? "Update game-side Shader:send and sendColor calls for “" + node.uniform.name + "”. Dynamic and indirect uses may be missing."
      : "Runtime uniform · GLSL does not initialize this value. Send it from your game before drawing.";
    const details = [make("p", warning)];
    if (data.sites.length) details.push(make("pre", data.sites.join("\n")));
    if (kind !== "demote") details.push(make("pre", binding(name, ty, node?.control.tokens, label)));
    open(title, ...details, make("h3", "Before"), make("pre", data.oldText || "∅"),
      make("h3", "After"), make("pre", data.newText || "∅"),
      apply);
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
    const { ty } = node.control;
    const actions = make("div", undefined, "controls");
    actions.append(button("Show card", () => reveal(node)), button("Rename", () => edit("rename", node)));
    if (ty === "Image") {
      actions.append(button(/noise/i.test(name) ? "Choose noise" : "Choose image", () => textures(name)),
        button("Sample at UV", () => sample(node)));
    } else actions.append(button("Demote", () => edit("demote", node)));
    section.append(make("pre", binding(name, ty, [], "Runtime")), actions);
  }
  function literals(section, node) {
    const { tokens, ty, exposable } = node.control;
    const version = graph.documentVersion;
    const set = values => {
      if (version !== graph.documentVersion) return false;
      edits.set(node, values);
      return true;
    };
    const ids = node.control.parts.map(i => graph.nodes[i].id);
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
      // Previews follow the field until it commits or cancels.
      let committed = false;
      const adjust = () => {
        live.tune(ids, input);
        live.adjust(ids[i], liveNumber(input.value, node.recipe));
      };
      input.oninput = () => {
        input.dataset.typing = "true";
        adjust();
      };
      input.onfocus = () => {
        committed = false;
        // A redraw restores a half-typed value before it restores focus.
        if (input.dataset.typing) adjust();
        else live.tune(ids, input);
      };
      if (scrubbable(token)) {
        input.dataset.scrub = "true";
        input.title = "Drag sideways or type";
        input.onpointerdown = event => beginScrub(event, node.recipe);
      }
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
        live.settle(committed);
      };
      input.onchange = () => {
        delete input.dataset.typing;
        if (input.value === token) return;
        try { committed = set(tokens.map((_, j) => i === j ? checked(input.value, node.recipe) : null)); }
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
      color.oninput = () => {
        live.tune(ids, color);
        recolor(tokens, color.value).forEach((value, i) => live.adjust(ids[i], value == null ? undefined : Number(value)));
      };
      color.onfocus = () => live.tune(ids, color);
      color.onblur = () => live.settle(false);
      color.onchange = () => {
        if (version !== graph.documentVersion) return live.settle(false);
        edits.setColor(node, color.value);
        live.settle(true);
      };
      actions.append(color, make("span", "RGB"));
    }
    if (ty === "float" && [0, 1].includes(Number(tokens[0]))) {
      actions.append(button("Mask " + Number(tokens[0]), () => set([Number(tokens[0]) ? "0.0" : "1.0"])));
    }
    if (node.recipe) actions.append(button("Reset " + node.recipe.reset, () => set(node.recipe.reset.split(" "))));
    if (exposable) actions.append(button("Expose as extern", () => edit("expose", node)));
    if (actions.childElementCount) section.append(actions);
  }
  function showUses(section, row, version) {
    const { node, label, uses } = row;
    if (!uses.length) return;
    const key = (node.key || node.id) + ":" + label;
    const list = make("div", undefined, "binding-uses");
    list.id = "control-uses-" + node.id;
    const toggle = button("", () => {
      if (expanded.has(key)) expanded.delete(key);
      else expanded.add(key);
      update();
    });
    toggle.className = "use-toggle";
    toggle.setAttribute("aria-controls", list.id);
    function update() {
      const open = expanded.has(key);
      toggle.textContent = (open ? "Hide " : "Show ") + uses.length + (uses.length === 1 ? " use" : " uses");
      toggle.setAttribute("aria-expanded", String(open));
      list.hidden = !open;
      if (!open || list.childElementCount || version !== graph.documentVersion) return;
      for (const index of uses) {
        const use = graph.nodes[index];
        const { line, character } = use.range.start;
        const position = "L" + (line + 1) + ":" + (character + 1);
        const snippet = useContext(graph.sourceText, use);
        const code = make("code");
        code.append(snippet.before, make("mark", snippet.value), snippet.after);
        const jump = button("", () => send("source", { id: use.id, documentVersion: version }));
        jump.title = position + " · " + code.textContent;
        jump.append(make("span", position), code);
        list.append(jump);
      }
    }
    update();
    section.append(toggle, list);
  }

  function controlRow(row) {
    const { node, label, ty, line, sprite } = row;
    const version = graph.documentVersion;
    const section = make("section");
    section.dataset.parameter = label;
    const head = make("div", undefined, "value-title");
    const name = make("strong", label);
    name.title = label;
    const type = make("code", ty);
    type.dataset.glsl = ty;
    const jump = button(line, () => send("source", { id: node.id, documentVersion: version }));
    jump.title = "Open " + label + " in GLSL";
    head.append(name, type, jump);
    section.append(head);
    if (sprite) section.append(button("Choose sprite", () => textures()));
    else if (node.uniform) runtime(section, node);
    else literals(section, node);
    showUses(section, row, version);
    return section;
  }

  function draw() {
    if (body.hidden) return;
    const groups = controlGroups(graph.nodes);
    const search = field("Filter controls", query);
    search.type = "search";
    search.placeholder = "Search bindings";
    search.title = "Filter by binding, type, value or line";
    const list = make("div");
    const header = make("div", undefined, "control-tools");
    const add = button("+ Parameter", () => edit("declare"), true);
    header.append(search, add);
    function render() {
      const matches = filterGroups(groups, query);
      list.replaceChildren();
      const varyings = require("./varyings").varyingGroup(graph, send, query, folded, passValue, manageVarying, addVertexStage, followStage, selectWire);
      if (varyings) list.append(varyings);
      for (const { id, title, rows } of matches) {
        const group = make("details");
        group.dataset.group = id;
        const summary = make("summary");
        summary.append(document.getElementById("inspect-down").content.cloneNode(true), title, make("span", rows.length));
        group.append(summary);
        group.open = !!query.trim() || !folded.has(id);
        group.ontoggle = () => {
          if (!group.isConnected || query.trim()) return;
          if (group.open) folded.delete(id);
          else folded.add(id);
        };
        // Bound the number of editors on large shaders. The full set
        // stays searchable, including bindings beyond the first page.
        const page = pages.get(id) || 100;
        for (const row of rows.slice(0, page)) group.append(controlRow(row));
        if (rows.length > page) {
          const more = button("Show more", () => {
            pages.set(id, page + 100);
            render();
            list.querySelector('[data-group="' + id + '"] section:nth-of-type(' + (page + 1) + ') button')?.focus();
          });
          group.append(more);
        }
        list.append(group);
      }
      if (!matches.length && !varyings) list.append(make("p", groups.some(group => group.rows.length)
        ? "No matching controls." : "No editable controls in this shader."));
    }
    search.oninput = () => {
      if (!query.trim()) unfilteredScroll = body.scrollTop;
      query = search.value;
      render();
      body.scrollTop = query.trim() ? 0 : unfilteredScroll;
    };
    render();
    body.replaceChildren(header, list);
  }
  function show(active) {
    // Inspector and Controls replace the Preview tab.
    document.dispatchEvent(new CustomEvent("tua-side-panel", { detail: active ? "controls" : "inspector" }));
    if (active === !body.hidden && inspector.hidden === active) return;
    if (!body.hidden) savedScroll = body.scrollTop;
    body.hidden = !active;
    inspector.hidden = active;
    tab.setAttribute("aria-pressed", String(active));
    inspect.setAttribute("aria-pressed", String(!active));
    if (active) {
      draw();
      body.scrollTop = savedScroll;
    } else body.replaceChildren();
  }
  dialog.oncancel = () => { request++; };
  tab.onclick = () => show(true);
  inspect.onclick = () => show(false);
  return {
    show, edit, edits, passValue, manageVarying, addVertexStage,
    revealVarying(site) {
      query = "";
      folded.delete("varyings");
      if (body.hidden) show(true);
      else draw();
      const link = [...body.querySelectorAll("[data-reference]")].find(b => b.dataset.reference === site.id);
      if (!link) return;
      link.setAttribute("aria-current", "location");
      link.scrollIntoView({ block: "center" });
      link.focus({ preventScroll: true });
    },
    pending() {
      if (dialog.open) close();
      body.inert = !edits.pending;
    },
    refresh() {
      const waiting = edits.pending;
      const acknowledged = edits.refresh();
      const lost = held?.isConnected && !body.contains(document.activeElement)
        && (document.activeElement === document.body || !document.activeElement);
      const active = lost ? held : document.activeElement;
      held = undefined;
      const focused = body.contains(active);
      const typingField = focused && active.matches("input, textarea, select");
      // Keep a field being typed into. A focused button must not keep stale
      // actions after an outside edit, so redraw and restore its focus.
      if (!body.inert && focused && ((typingField && !waiting) || (!acknowledged && edits.pending))) return;
      const button = focused && !typingField && [...active.attributes]
        .filter(a => a.name.startsWith("data-")).map(a => "[" + a.name + '="' + CSS.escape(a.value) + '"]').join("");
      const scroll = body.scrollTop;
      const searching = focused && active.type === "search";
      const component = acknowledged && focused && active.dataset.component;
      const typing = component && active.dataset.typing;
      const selection = (component || searching) && [active.selectionStart, active.selectionEnd, active.selectionDirection];
      body.inert = false;
      draw();
      body.scrollTop = scroll;
      if (button) body.querySelector(button)?.focus({ preventScroll: true });
      if (!component && !searching) return;
      const field = body.querySelector(searching ? 'input[type="search"]' : '[data-component="' + component + '"]');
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
