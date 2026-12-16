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

function varyingGroup(graph, send, query, folded, passValue) {
  const version = graph.documentVersion;
  const rows = (graph.varyings || []).filter(row => [row.name, ...row.types, "varying",
    row.engine ? "LÖVE" : "vertex pixel"].join(" ").toLowerCase().includes(query.trim().toLowerCase()));
  const offer = graph.stageLink && "pass value varying vertex pixel".includes(query.trim().toLowerCase());
  if (!rows.length && !offer) return;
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
    const section = make("section");
    section.dataset.varying = row.name;
    const title = make("div", undefined, "value-title");
    title.append(make("strong", row.name), make("code", row.types.join(" / ")));
    section.append(title);
    if (row.engine) section.append(make("small", "Provided by LÖVE"));
    if (row.conditional || row.declarations.length > 1 || row.engine && row.declarations.length) {
      section.append(make("small", row.conditional ? "Conditional · check each branch" : "Ambiguous declaration", "varying-warning"));
    }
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
        link.onclick = () => send("source", { id: site.id, documentVersion: version });
        line.append(link);
      }
      section.append(line);
    }
    group.append(section);
  }
  return group;
}

module.exports = { varyingAt, varyingGroup };
