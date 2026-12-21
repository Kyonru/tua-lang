"use strict";

const { make } = require("./inspector");
const groups = [
  ["declarations", "Declaration"],
  ["writes", "Vertex writes"],
  ["reads", "Pixel reads"],
  ["unresolved", "Other references"],
];

function varyingAt(graph, offset) {
  if (offset == null) return;
  for (const row of graph.varyings || []) {
    for (const [key] of groups) {
      const index = row[key].find(i => graph.nodes[i].start <= offset && offset < graph.nodes[i].end);
      if (index != null) return graph.nodes[index];
    }
  }
}

function ownedVarying(row) {
  return !!row && !row.engine && !row.conditional && row.declarations.length === 1
    && row.types.length === 1 && !row.unresolved.length;
}

function reusableVaryings(graph, from, ty) {
  if (!from || !ty) return [];
  return (graph.varyings || []).filter(row =>
    ownedVarying(row) && row.route && row.writes.length === 1
    && row.expression === from && row.types[0] === ty);
}

// Validators report a line, and attachDiagnostics may anchor it to the
// enclosing statement. Match each declaration, write and read by its line.
function siteDiagnostics(graph, row) {
  const lines = new Map();
  for (const [key] of groups) {
    for (const index of row[key] || []) {
      const node = graph.nodes[index];
      if (node && !lines.has(node.range.start.line)) lines.set(node.range.start.line, node);
    }
  }
  const seen = new Set();
  const out = [];
  for (const holder of graph.nodes) {
    for (const diag of holder.diagnostics || []) {
      const node = lines.get(diag.line);
      const id = diag.line + ":" + diag.text;
      if (!node || seen.has(id)) continue;
      seen.add(id);
      out.push({ ...diag, node });
    }
  }
  return out;
}

function varyingCard(row, graph, send, { manage, follow, previewWire, highlightRead, selectWire } = {}) {
  const version = graph.documentVersion;
  const section = make("section");
  section.dataset.varying = row.name;
  const title = make("div", undefined, "value-title");
  title.append(make("strong", row.name), make("code", row.types.join(" / ")));
  section.append(title);
  if (row.engine) {
    section.append(make("small", "Provided by LÖVE"));
  } else if (row.conditional || row.declarations.length > 1 || row.unresolved.length) {
    section.append(make("small",
      row.conditional ? "Conditional · check each branch (edit in GLSL)"
        : row.declarations.length > 1 ? "Ambiguous declaration (edit in GLSL)"
          : "Has helper or ambiguous references (edit in GLSL)",
      "varying-warning"));
  } else if (row.route) {
    section.append(make("small",
      "Interpolated across stages" + (row.expression ? " · " + row.expression : "")
        + " (not recomputed per pixel)",
      "stage-wire-badge"));
  }
  const owned = !graph.sourceWires && ownedVarying(row);
  for (const [key, label] of groups) {
    if (!row[key].length && (row.engine || key === "unresolved")) continue;
    const line = make("div", undefined, "varying-sites");
    line.append(make("span", label));
    if (!row[key].length) line.append(make("small", "None found"));
    for (const index of row[key]) {
      const site = graph.nodes[index];
      const { line: number, character } = site.range.start;
      const link = make("button", "L" + (number + 1));
      link.title = label + " · " + row.name + " · " + (number + 1) + ":" + (character + 1);
      link.dataset.site = key;
      link.dataset.reference = site.id;
      if (highlightRead != null && index === highlightRead) link.setAttribute("aria-current", "location");
      link.onclick = () => send("source", { id: site.id, documentVersion: version });
      line.append(link);
      if (follow && (key === "writes" || key === "reads")) {
        const jump = make("button", "Follow");
        jump.dataset.follow = key;
        jump.dataset.reference = site.id;
        jump.title = "Reveal and select " + (key === "writes" ? "vertex producer" : "pixel consumer")
          + " (unfolds hidden stage)";
        jump.onclick = () => follow(index);
        line.append(jump);
      }
      if (manage && owned && key === "reads") {
        const replace = make("button", "Replace…");
        replace.dataset.replaceRead = site.id;
        replace.title = "Replace only this pixel read";
        replace.onclick = () => manage("replaceRead", row, { read: site.id });
        line.append(replace);
      }
    }
    section.append(line);
  }
  const diags = siteDiagnostics(graph, row);
  if (diags.length) {
    const list = make("ul", undefined, "varying-diagnostics");
    for (const diag of diags) {
      const item = make("li");
      item.append(make("strong", diag.label || "Validator"), " ", diag.text, " ");
      const jump = make("button", "L" + (diag.line + 1));
      jump.onclick = () => send("source", { id: diag.node.id, documentVersion: version });
      item.append(jump);
      list.append(item);
    }
    section.append(list);
  }
  if (manage && owned) {
    const actions = make("div", undefined, "controls varying-actions");
    const rename = make("button", "Rename…");
    rename.dataset.renameVarying = row.name;
    rename.onclick = () => manage("rename", row);
    actions.append(rename);
    if (row.route && row.writes.length === 1) {
      const prod = make("button", "Producer…");
      prod.dataset.changeProducer = row.name;
      prod.onclick = () => manage("changeProducer", row);
      actions.append(prod);
    }
    if (selectWire && row.route && row.reads.length) {
      const pick = make("button", "Select wire");
      pick.dataset.selectWire = row.name;
      pick.title = "Select the stage wire to inspect it and open Code Preview";
      pick.onclick = () => selectWire(row.name);
      actions.append(pick);
    }
    if (previewWire) {
      const preview = make("button", "Preview Code");
      preview.dataset.previewStageWire = row.name;
      preview.onclick = () => previewWire();
      actions.append(preview);
    }
    const remove = make("button", "Remove…");
    remove.dataset.removeVarying = row.name;
    if (row.reads.length > 0) {
      remove.disabled = true;
      remove.title = "Replace or remove all " + row.reads.length + " pixel read(s) first";
    } else if (row.writes.length > 1) {
      remove.disabled = true;
      remove.title = "Multiple vertex writes found; remove this varying in GLSL";
    } else {
      remove.onclick = () => manage("remove", row);
    }
    actions.append(remove);
    section.append(actions);
  }
  return section;
}

function varyingGroup(graph, send, query, folded, passValue, manage, addVertexStage, follow, selectWire) {
  const rows = (graph.varyings || []).filter(row => [row.name, ...row.types, "varying",
    row.engine ? "LÖVE" : "vertex pixel"].join(" ").toLowerCase().includes(query.trim().toLowerCase()));
  const term = query.trim().toLowerCase();
  const offer = graph.stageLink && "pass value varying vertex pixel".includes(term);
  const offerVertex = graph.canAddVertex && "add vertex position stage".includes(term);
  if (!rows.length && !offer && !offerVertex) return;
  const group = make("details");
  group.dataset.group = "varyings";
  const summary = make("summary");
  summary.append(document.getElementById("inspect-down").content.cloneNode(true), "Varyings", make("span", rows.length));
  group.append(summary);
  group.open = !!query || !folded.has("varyings");
  group.ontoggle = () => {
    if (!group.isConnected || query) return;
    if (group.open) folded.delete("varyings");
    else folded.add("varyings");
  };
  if (offerVertex && addVertexStage) {
    const action = make("section");
    const add = make("button", "Add vertex stage…", "primary");
    add.dataset.addVertexStage = "";
    add.onclick = () => addVertexStage();
    action.append(add, make("small", "Preview adding a standard position() entry before editing it."));
    group.append(action);
  }
  if (offer) {
    const action = make("section");
    if (graph.stageLink.reason) {
      action.append(make("small", graph.stageLink.reason, "varying-warning"));
    } else {
      const pass = make("button", "Pass value…");
      pass.dataset.passValue = "";
      pass.onclick = () => passValue();
      action.append(pass);
    }
    group.append(action);
  }
  for (const row of rows) {
    group.append(varyingCard(row, graph, send, { manage, follow, selectWire }));
  }
  return group;
}

// Code Preview for a selected stage wire: the vertex write, the shared
// declaration and the receiving pixel read, each in its whole statement.
function stagePreview(graph, wire) {
  const row = (graph.varyings || []).find(v => v.name === (wire.data?.varying || wire.label));
  if (!row) return;
  const { nodes, sourceText } = graph;
  const part = index => {
    const node = nodes[index];
    if (!node) return;
    let statement = node;
    while (statement.parent != null && !/(_statement|declaration)$/.test(statement.kind)) {
      statement = nodes[statement.parent];
    }
    return { id: statement.id, line: node.range.start.line, text: sourceText.slice(statement.start, statement.end) };
  };
  return {
    name: row.name,
    type: row.types?.[0] || wire.data?.type || "",
    readCount: row.reads.length,
    declaration: part(row.declarations[0]),
    write: part(wire.data?.write ?? row.writes[0]),
    read: part(wire.data?.read ?? row.reads[0]),
    diagnostics: siteDiagnostics(graph, row),
  };
}

// The assigned expression in position() and the read in effect(), by node id.
function stageWireEnds(graph, edge) {
  const row = (graph.varyings || []).find(v => v.name === (edge.data?.varying || edge.label));
  const write = edge.data?.write ?? row?.writes[0];
  const read = graph.nodes[edge.data?.read ?? row?.reads[0]];
  const parent = graph.nodes[write]?.parent;
  const value = graph.nodes.findLast((node, i) => node.parent === parent && i !== write && node.kind !== "comment");
  return parent != null && value && read ? { write: value.id, read: read.id } : undefined;
}

// The value at each vertex beside what the pixel stage reads from the wire.
function stageWirePreviews({ write, read }, name) {
  const wrap = make("div", undefined, "stage-wire-previews");
  for (const [id, view, caption] of [[write, "points", "At each vertex"], [read, "mesh", "Read by pixels"]]) {
    const figure = make("figure");
    const holder = make("div", undefined, "node-preview");
    holder.dataset.previewNode = id;
    holder.dataset.previewView = view;
    holder.setAttribute("role", "img");
    holder.setAttribute("aria-label", name + ", " + caption.toLowerCase());
    figure.append(holder, make("figcaption", caption));
    wrap.append(figure);
  }
  const note = make("small");
  note.dataset.previewNote = "";
  wrap.append(note);
  return wrap;
}

function stageWireSection(edge, graph, actions) {
  const row = (graph.varyings || []).find(v => v.name === (edge.data?.varying || edge.label));
  if (!row) return;
  const wrap = make("section", undefined, "inspect-stage-wire");
  wrap.dataset.stageWire = row.name;
  wrap.append(make("h3", "Stage wire · " + row.name));
  const ends = stageWireEnds(graph, edge);
  if (ends) wrap.append(stageWirePreviews(ends, row.name));
  wrap.append(varyingCard(row, graph, actions.send, {
    manage: actions.manage,
    follow: actions.follow,
    previewWire: actions.previewWire,
    highlightRead: edge.data?.read,
  }));
  return wrap;
}

module.exports = { varyingAt, varyingGroup, varyingCard, stageWireSection, stageWireEnds, stagePreview, ownedVarying, reusableVaryings, siteDiagnostics };
