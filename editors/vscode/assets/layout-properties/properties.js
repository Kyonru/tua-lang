"use strict";
const vscode = acquireVsCodeApi();
const byId = id => document.getElementById(id);
const axes = ["width", "height"];
const sides = ["top", "right", "bottom", "left"];
const cap = name => name[0].toUpperCase() + name.slice(1);
const num = value => Number.isFinite(value) ? String(Math.round(value * 100) / 100) : "—";
const size = rect => num(rect?.width) + " × " + num(rect?.height);
const point = rect => num(rect.x) + ", " + num(rect.y);
const controls = {};
let model, drag, activeGuide;
function node(tag, parent, text) {
  const item = document.createElement(tag);
  if (text != null) item.textContent = text;
  parent.append(item);
  return item;
}
function send(type, data) {
  if (model?.key) vscode.postMessage({ type, key: model.key, ...data });
}
function edit(field, value) {
  send("trial", { field, value });
}
for (const id of ["guides", "source", "apply", "reset"]) byId(id).onclick = () => send(id);

const tabs = [...document.querySelectorAll("[role=tab]")];
function selectTab(target) {
  for (const tab of tabs) {
    const active = target === tab;
    tab.setAttribute("aria-selected", String(active));
    tab.tabIndex = active ? 0 : -1;
    byId(tab.getAttribute("aria-controls")).hidden = !active;
  }
  vscode.setState({ tab: tabs.indexOf(target) });
}
const initial = tabs[vscode.getState()?.tab];
if (initial) selectTab(initial);
for (const tab of tabs) {
  tab.onclick = () => selectTab(tab);
  tab.onkeydown = event => {
    if (["ArrowLeft", "ArrowRight", "Home", "End"].includes(event.key)) {
      const next = event.key === "Home" ? tabs[0] : event.key === "End" ? tabs[1] : tabs[1 - tabs.indexOf(tab)];
      selectTab(next);
      next.focus();
      event.preventDefault();
    }
  };
}

function guide(target) {
  const region = target?.closest?.("[data-guide]");
  if (region === activeGuide) return;
  activeGuide?.classList.remove("active");
  activeGuide = region;
  activeGuide?.classList.add("active");
  edit("hover", Number(region?.dataset.guide || 0));
}
document.addEventListener("pointerover", event => guide(event.target));
document.addEventListener("pointerout", event => guide(event.relatedTarget));
window.addEventListener("blur", () => guide(null));

function clamp(value, input) {
  return Math.round(Math.max(+input.dataset.low, Math.min(+input.dataset.high, value)));
}

// Use a stable input for the entire gesture. The game may return multiple
// samples while a value is being typed or scrubbed.
function numberField(parent, label, field) {
  const input = node("input", parent);
  input.className = "scrub";
  input.inputMode = "numeric";
  input.setAttribute("aria-label", label);
  input.title = label + " · Drag or use ↑ ↓ to adjust. Shift steps by 10.";
  let current, dirty = false;
  function commit(n) {
    const value = clamp(n, input);
    input.value = String(value);
    if (value !== current) {
      current = value;
      edit(field(), value);
    }
    dirty = false;
  }
  input.onfocus = () => input.select();
  input.ondblclick = () => input.select();
  input.oninput = () => { dirty = true; };
  input.onblur = () => {
    if (dirty && model?.key && /^\d+$/.test(input.value)) commit(Number(input.value));
    else input.value = num(current);
    dirty = false;
  };
  input.onkeydown = event => {
    if (event.key === "Escape") {
      dirty = false;
      input.blur();
    } else if (event.key === "Enter") input.blur();
    else if (event.key === "ArrowUp" || event.key === "ArrowDown") {
      event.preventDefault();
      commit((Number(input.value) || 0) + (event.key === "ArrowUp" ? 1 : -1) * (event.shiftKey ? 10 : 1));
      input.select();
    }
  };
  input.onpointerdown = event => {
    if (event.button !== 0 || document.activeElement === input || !Number.isFinite(current)) return;
    input.setPointerCapture(event.pointerId);
    drag = { input, start: event.clientX, value: current, last: 0, moved: false };
  };
  function move(event, last) {
    if (drag?.input !== input) return;
    const dx = event.clientX - drag.start;
    if (!drag.moved && Math.abs(dx) < 3) return;
    drag.moved = true;
    const value = clamp(drag.value + dx * (event.shiftKey ? 10 : 1), input);
    input.value = String(value);
    if (last || event.timeStamp - drag.last >= 34) {
      commit(value);
      drag.last = event.timeStamp;
    }
  }
  input.onpointermove = event => move(event, false);
  input.onpointerup = event => {
    move(event, true);
    if (drag?.moved) input.blur();
    drag = undefined;
  };
  input.onlostpointercapture = () => {
    if (drag?.input === input) {
      drag = undefined;
      input.value = num(current);
    }
  };
  return (value, enabled, low = 0, high = 65535) => {
    input.disabled = !enabled || !model.detail.editable;
    input.dataset.low = low;
    input.dataset.high = Math.min(65535, high);
    if (drag?.input === input || dirty) return;
    current = value;
    if (input.value !== num(value)) input.value = num(value);
  };
}

for (const name of axes) {
  const title = cap(name);
  const row = node("div", byId("axes"));
  row.className = "field";
  const label = node("label", row, title);
  label.htmlFor = name;
  const mode = node("select", row);
  mode.id = name;
  for (const option of ["fixed", "fill", "fit"]) node("option", mode, cap(option)).value = option;
  const value = node("div", row);
  value.className = "value";
  const set = numberField(value, title, () => mode.value === "fill" ? "fill" + title : name);
  const unit = node("span", value);
  const readout = node("span", row);
  readout.className = "readout";
  mode.onchange = () => {
    if (mode.value === "fixed") edit(name, Math.min(65535, Math.round(model.detail[name].assigned)));
    else edit(mode.value + title, 1);
  };
  const limits = node("details", byId("axes"));
  node("summary", limits, "Limits");
  const update = ["min", "max"].map(bound => {
    const line = node("div", limits);
    line.className = "limit";
    const toggle = node("label", line);
    const check = node("input", toggle);
    check.type = "checkbox";
    check.setAttribute("aria-label", "Enable " + bound + " " + name);
    toggle.append(cap(bound));
    const field = bound + title;
    const lower = bound === "min";
    let saved;
    const updateValue = numberField(line, cap(bound) + " " + name, () => field);
    check.onchange = () => {
      const a = model.detail[name];
      if (!check.checked) {
        saved = { key: model.key, value: a[bound + "imum"] };
        edit(lower ? field : "uncap" + title, 0);
      } else {
        const next = saved?.key === model.key ? saved.value : Math.max(1, Math.round(a.assigned));
        edit(field, Math.min(65535, Math.round(lower ? Math.min(a.maximum ?? 65535, next) : Math.max(a.minimum, next))));
      }
    };
    return a => {
      check.checked = lower ? a.minimum > 0 : Number.isFinite(a.maximum);
      check.disabled = !model.detail.editable;
      updateValue(a[bound + "imum"], check.checked, lower ? 0 : Math.ceil(a.minimum), lower ? Math.floor(a.maximum ?? 65535) : 65535);
    };
  });
  controls[name] = data => {
    const a = data[name];
    label.classList.toggle("changed", Boolean(data.changes?.[name]));
    mode.value = a.mode;
    mode.disabled = !data.editable;
    limits.hidden = a.mode === "fixed";
    value.hidden = a.mode === "fit";
    readout.hidden = !value.hidden;
    readout.textContent = num(a.assigned) + " px";
    const fill = a.mode === "fill";
    unit.textContent = fill ? "×" : "px";
    unit.title = fill ? "Fill weight" : "Fixed pixels";
    set(fill ? a.weight : a.assigned, !value.hidden, fill ? 1 : 0);
    for (const render of update) render(a);
  };
}
const link = byId("link");
for (const side of sides) {
  const label = node("label", byId("padding"), cap(side));
  label.dataset.guide = "4";
  const set = numberField(label, cap(side) + " padding", () => link.checked ? "padding" : side);
  const edge = byId(side);
  edge.title = "Edit " + side + " padding";
  edge.onclick = () => {
    selectTab(tabs[0]);
    label.querySelector("input").focus();
  };
  controls[side] = data => {
    label.classList.toggle("changed", Boolean(data.changes?.padding && data[side] !== data.changes.padding[side]));
    set(data[side], true);
    edge.textContent = num(data[side]);
    edge.disabled = !data.editable;
    edge.setAttribute("aria-label", cap(side) + " padding, " + num(data[side]) + " pixels");
  };
}
const gap = byId("gap");
const gapLabel = node("label", gap, "Gap");
const setGap = numberField(gap, "Gap", () => "gap");
controls.gap = data => {
  gap.hidden = !["row", "column", "wrap", "grid"].includes(model.kind);
  gapLabel.classList.toggle("changed", Boolean(data.changes?.gap));
  setGap(data.gap, !gap.hidden);
};

const metrics = ["required", "requested", "available", "assigned", "shortfall"].map(key => {
  const tr = node("tr", byId("metrics"));
  node("th", tr, key === "requested" ? "Preferred" : cap(key)).scope = "row";
  const cells = axes.map(() => node("td", tr));
  return data => {
    axes.forEach((axis, i) => {
      const value = axis === "height" && key === "shortfall" && model.scrollOnly ? 0 : data[axis][key];
      cells[i].textContent = num(value);
      cells[i].classList.toggle("shortfall", key === "shortfall" && value > 0);
    });
  };
});
function explanation(title, a) {
  if (a.shortfall > 0 && !(title === "Height" && model.scrollOnly)) {
    if (a.limit === "available") return title + " needs " + num(a.requested) + " px, but the parent offers " + num(a.available) + " px.";
    return title + " needs " + num(a.required) + " px. The " + a.limit + " size leaves " + num(a.assigned) + " px.";
  }
  if (a.mode === "fixed") return title + " is fixed at " + num(a.assigned) + " px.";
  const range = num(a.minimum) + "–" + (a.maximum == null ? "∞" : num(a.maximum));
  return title + (a.mode === "fit" ? " fits the measured content" : " fills with weight " + num(a.weight)) + " within " + range + " px.";
}
function render(data) {
  for (const update of Object.values(controls)) update(data);
  for (const update of metrics) update(data);
  byId("available").textContent = num(data.width.available) + " × " + num(data.height.available);
  byId("content").textContent = size(data.inner);
  byId("assigned").textContent = size(data.target);
  byId("position").textContent = "X " + num(data.target.x) + "   Y " + num(data.target.y);
  const issues = [];
  for (const name of axes) {
    const a = data[name];
    byId("reason" + cap(name)).textContent = explanation(cap(name), a);
    if (a.shortfall > 0 && !(model.scrollOnly && name === "height")) issues.push(cap(name) + " short by " + num(a.shortfall) + " px");
  }
  if (!issues.length && model.fits === false && !model.scrollOnly) issues.push("Check children for overflow");
  byId("warning").hidden = !issues.length;
  byId("warning").textContent = issues.join(" · ");
  const list = byId("details");
  list.replaceChildren();
  function fact(label, value) {
    node("dt", list, label);
    node("dd", list, value);
  }
  if (data.presented) fact("On screen", size(data.presented) + " at " + point(data.presented));
  if (data.clip) fact("Clip", size(data.clip) + " at " + point(data.clip));
  fact("Anchor", point({ x: data.anchorX, y: data.anchorY }));
  fact("Root pass", num(data.measured) + " measured · " + num(data.arranged) + " arranged");
  document.querySelector("footer").hidden = !data.changes && !data.editError;
  byId("apply").disabled = !model.canApply;
  byId("reset").disabled = !data.changes;
  byId("feedback").textContent = data.editError ? "Couldn’t apply the last change. Check the limits." :
    model.canApply ? "Temporary changes" : "Preview only. Source edits need matching numeric literals in a single declaration.";
}

window.addEventListener("message", event => {
  const next = event.data;
  if (model?.key !== next.key) {
    drag = undefined;
    // Never commit unfinished input to another selection.
    model = undefined;
    document.activeElement?.blur();
    guide(null);
    for (const item of document.querySelectorAll("details")) item.open = false;
    link.checked = sides.every(side => next.detail?.[side] === next.detail?.left);
    window.scrollTo(0, 0);
  }
  model = next;
  const empty = !model.detail?.width || !model.detail?.height;
  byId("empty").hidden = !empty;
  document.querySelector("main").hidden = empty;
  if (empty) {
    byId("empty").textContent = model.status === "offline" ? "Run a game with the Layout Inspector." :
      model.status === "picking" ? "Click a box in the game." : "Select a box in the Runtime Inspector.";
    return;
  }
  byId("name").textContent = model.names.at(-1);
  byId("crumb").textContent = model.names.slice(0, -1).join("  ›  ");
  byId("source").hidden = !model.source;
  byId("source").textContent = model.source || "";
  byId("kind").textContent = "Layout." + model.kind + (model.paused ? " · Paused" : "");
  render(model.detail);
});
vscode.postMessage({ type: "ready" });
