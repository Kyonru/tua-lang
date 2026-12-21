"use strict";

// Fixed port coordinates allow offscreen wires to render before the card mounts.
const { sourceOutputs, vectorChannels } = require("../drafts");
const { arrangeCalculations } = require("./calculation-layout");
const { parameterOutputs } = require("./shader-parameters");
const { declarationName } = require("./values");
const { templates } = require("../presets");
const width = 176;
const portY = 62;
const rowHeight = 26;
const names = new Map(Object.entries({
  "+": "Add", "-": "Subtract", "*": "Multiply", "/": "Divide", "%": "Remainder",
  "=": "Assign", "+=": "Add and assign", "-=": "Subtract and assign",
  "*=": "Multiply and assign", "/=": "Divide and assign",
}));
const wrappers = new Set(["statement", "simple_statement", "statement_list", "compound_statement",
  "expression_statement", "declarator_list", "declarator", "argument_list"]);

// One card shows a #define that gives a value or takes inputs.
function defines(node) {
  return node?.macroType || node?.kind === "preproc_function_def" && node.parameters;
}

function describe(node, children, compact) {
  if (compact && node.uniform) return [node.uniform.external ? "Extern" : "Uniform", node.uniform.name];
  if (compact && node.builtin) {
    const title = node.builtin.title;
    if (title === "Texel") return ["Texture", title];
    if (title.startsWith("Vector ") || ["Dot product", "Cross product", "Distance", "Normalize", "Length", "Reflect"].includes(title)) {
      return ["Vector", title];
    }
    return ["Math", title];
  }
  if (compact && (node.macroType || node.parameters)) return ["Macro", children[0].label];
  if (node.function) return ["Subgraph", node.function.name];
  if (node.callee != null) return ["Subgraph", children[0]?.label || node.label];
  if (node.kind === "bool_literal") return ["Input", node.wire?.name || "Boolean"];
  if (node.numeric) return ["Input", node.wire?.name || "Number"];
  if (node.macroInvocation) return ["Macro", node.label];
  if (node.kind === "function_call") return ["Function", children[0]?.label || node.label];
  if (node.operator) return ["Math", names.get(node.operator) || node.operator];
  if (node.kind === "return_statement") return ["Output", "Return"];
  if (node.kind === "identifier" || node.kind === "field_expression") return ["Input", node.label];
  if (node.kind === "ERROR") return ["Source", "Incomplete block"];
  return ["Source", node.label || node.kind];
}

function portLabel(kind, index) {
  if (kind === "assignment_expression") return index ? "Value" : "Target";
  if (kind === "binary_expression") return index ? "B" : "A";
  if (kind === "conditional_expression") return ["Test", "True", "False"][index];
  if (kind === "function_call" || kind === "argument_list") return "In " + (index + 1);
  return "In";
}

// `vec4(color.rgb, 1.0)` fills XYZ, then W. Name the components each argument
// fills, so a second argument never reads as the blue channel.
function componentLabels(title, types) {
  const size = { "Vector 3": 3, "Vector 4": 4 }[title];
  if (!size || types.length < 2 || types.length === size) return;
  const widths = types.map(type => type === "float" ? 1 : Number(/^vec([234])$/.exec(type)?.[1]));
  if (widths.reduce((sum, width) => sum + width, 0) !== size) return;
  let at = 0;
  return widths.map(width => "XYZW".slice(at, at += width));
}

function handle(type, id, y) {
  const left = type === "target";
  return { id, type, position: left ? "left" : "right", x: left ? -6 : width - 6, y: y - 6, width: 12, height: 12 };
}

function canLink(output, input, sourceIndex) {
  const a = output?.wire;
  const b = input?.wire;
  if (output?.uniform) {
    return Boolean(output.uniform.connectable && input?.numeric && input.expressionInput && b?.scalar === "float"
      && input.floatOwner != null && sourceIndex < input.floatOwner && !output.uniform.shadowed.includes(input.floatOwner));
  }
  if (input?.builtin || (output?.builtin && output.start <= input?.start && input.start < output.end)) return false;
  return Boolean((output?.numeric || output?.builtin || output?.kind === "bool_literal") && input?.expressionInput && output.id !== input.id
    && a && b && a.block === b.block && a.scalar === b.scalar
    && (!a.name || a.statement < b.statement) && b.binding !== sourceIndex);
}

function channelHeight(count) {
  return portY + 20 + rowHeight * (count - 1);
}

// Reserve room for the extra swizzles exposed by the committed vector.
function placementHeight(op, height) {
  if (op.outputs.length < 2 || op.inputs.length !== 1) return height;
  const channels = sourceOutputs({ socket: { type: op.inputs[0].type } });
  return Math.max(height, channelHeight(channels.length));
}

// Place auto-added cards near the requested point without covering sockets.
// A deliberate drag still lands at the exact pointer coordinates.
function freePosition(items, point, w, h, bounds) {
  const blocked = (x, y) => items.some(n => x < n.position.x + n.width + 20 && x + w + 20 > n.position.x
    && y < n.position.y + n.height + 16 && y + h + 16 > n.position.y);
  if (!blocked(point.x, point.y)) return point;
  // In each nearby column, walk out of overlapping vertical intervals.
  const candidates = [];
  for (const x of [point.x, point.x - w - 32, point.x + w + 32]) {
    const spans = items.filter(n => x < n.position.x + n.width + 20 && x + w + 20 > n.position.x)
      .map(n => [n.position.y - h - 24, n.position.y + n.height + 24]);
    let top = point.y;
    let bottom = point.y;
    for (const [a, b] of spans.sort((a, b) => a[0] - b[0])) {
      if (a < bottom && bottom < b) bottom = b;
    }
    for (const [a, b] of spans.sort((a, b) => b[1] - a[1])) {
      if (a < top && top < b) top = a;
    }
    candidates.push({ x, y: top }, { x, y: bottom });
  }
  const distance = p => Math.hypot(p.x - point.x, p.y - point.y);
  candidates.sort((a, b) => distance(a) - distance(b));
  if (!bounds) return candidates[0];
  return candidates.find(p => p.x >= bounds.left && p.x + w <= bounds.right
    && p.y >= bounds.top && p.y + h <= bounds.bottom) || candidates[0];
}

// Place a new source beside its input, clear of the operand being replaced.
// Prefer a straight wire. Avoid covering another card or its handles.
function inputPosition(items, target, input, height, split = false) {
  const y = target.position.y + (target.data.ports?.find(p => p.id === input)?.y ?? portY) - portY;
  const gap = width + 60;
  const columns = split ? [2, 1, 3] : [1, 2, 3];
  for (let row = 0; ; row++) {
    for (const offset of row ? [row, -row] : [0]) {
      for (const column of columns) {
        const x = target.position.x - column * gap;
        const top = y + offset * (height + 24);
        if (!items.some(n => x < n.position.x + n.width + 20 && x + width + 20 > n.position.x
          && top < n.position.y + n.height + 16 && top + height + 16 > n.position.y)) return { x, y: top };
      }
    }
  }
}

// Compact cards can represent several source nodes. Fold only plain type
// syntax, keeping diagnostics, macros and user-positioned details accessible.
const typeSyntax = new Set(["type", "type_specifier", "type_identifier", "type_qualifier",
  "storage_qualifier", "precision_qualifier", "const_qualifier"]);

function foldableTypes(nodes, layout, collapsed) {
  const blocked = new Set();
  const foldable = new Set();
  for (let i = nodes.length - 1; i >= 0; i--) {
    const node = nodes[i];
    if (typeSyntax.has(node.kind) && !node.diagnostics && !node.macroInvocation
        && !layout.positions[node.key] && !collapsed.has(node.key) && !blocked.has(i)) {
      foldable.add(i);
    } else if (typeSyntax.has(nodes[node.parent]?.kind)) {
      blocked.add(node.parent);
    }
  }
  return foldable;
}

// Keep the original indices for the LSP and the exact destination of each wire.
function projectFlow({ nodes, varyings = [], layout, operations, canSaveLayout, documentVersion, syntax = false, scope, foldedStages, reveal,
  expandedInputs = new Set(), receivers = new Map(), draftNodes = [] }) {
  const collapsed = new Set(layout.collapsed);
  const visible = [];
  const byIndex = new Map();
  const roots = [];
  const children = new Map();
  const imports = new Set();
  const parameters = new Map();
  const coordinates = new Map();
  const engineInputs = new Map();
  const locals = new Map();
  const focus = nodes[scope];
  const storage = new Set();
  const keep = new Set();
  if (!syntax) {
    for (let i = nodes.length - 1; i >= 0; i--) {
      const node = nodes[i];
      if (node.diagnostics || layout.positions[node.key] || collapsed.has(node.key)) keep.add(i);
      if (keep.has(i) && node.parent != null) keep.add(node.parent);
    }
  }
  const types = syntax ? undefined : foldableTypes(nodes, layout, collapsed);
  const hasCode = nodes.some(node => node.kind !== "comment");
  for (const [index, node] of nodes.entries()) {
    if (!syntax && focus && node.uniform && (layout.positions[node.key] || receivers.has(node.id)) && index < scope
        && !node.uniform.shadowed.includes(scope)) imports.add(index);
    if (!syntax && focus && node.uniformSource != null && node.start >= focus.start && node.end <= focus.end) {
      imports.add(node.uniformSource);
    }
    // Fold only standalone storage proven to belong to an out socket.
    // The syntax view, diagnostics and manually placed details take priority.
    if (!syntax && nodes[node.callee]?.function?.operation && node.socket && !node.diagnostics) {
      for (const result of node.results || []) {
        if (result.storage == null) continue;
        let i = result.storage;
        while (i != null && nodes[i].kind !== "local_declaration") i = nodes[i].parent;
        const decl = nodes[i];
        if (decl && decl.label === result.type + " " + result.name + ";"
            && !keep.has(i)) storage.add(i);
      }
    }
    if (!children.has(node.parent)) children.set(node.parent, []);
    children.get(node.parent).push(node);
  }
  // Functions and uniforms inside a guard are typed only when core proved its
  // stage. Show what the block holds as if it stood on its own.
  // Keep the authored wrapper in syntax mode, including its source range.
  const guards = new Set();
  if (!syntax) for (const node of nodes) {
    if ((node.function || node.uniform) && nodes[node.parent]?.kind === "preproc_ifdef" && !nodes[node.parent].diagnostics) {
      guards.add(node.parent);
    }
  }
  nodes.forEach((node, index) => {
    if (storage.has(index) || guards.has(index)) return;
    const stageRoot = guards.has(node.parent) && node.kind !== "identifier";
    if (!syntax && scope == null && (node.function?.operation || node.presetDefinition) && !keep.has(index)) return;
    if (scope != null && (node.parent == null || stageRoot) && scope !== index && !imports.has(index)) return;
    if (!syntax && node.kind === "parameter_declaration" && ["pixel", "vertex"].includes(node.socket?.stage)) {
      // Keep ordinary stage reads compact until the user places their
      // declaration. Coordinate cards already share X and Y by default.
      const needed = layout.positions[node.key] || receivers.has(node.id);
      if (node.socket.type !== "vec2" && !needed) return;
      const owner = byIndex.get(node.socket.owner);
      const port = owner?.node.function?.ports[node.parameterIndex];
      if (!port || !owner || (owner.collapsed && !needed)) return;
      const entry = { node, title: port.name, category: "Input", family: "Input · " + port.type,
        sourceIndex: index, children: [], depth: 1, documentVersion, coordinate: true,
        aliases: [], expanded: expandedInputs.has(node.key || node.id) };
      coordinates.set(index, entry);
      visible.push(entry);
      return;
    }
    const parameter = !syntax && node.kind === "parameter_declaration" && node.socket?.owner === scope
      && focus?.function?.ports?.[node.parameterIndex];
    if (parameter) {
      const entry = { node, title: parameter.name, category: "Input", family: "Subgraph input", output: parameter.type,
        sourceIndex: index, children: [], depth: 1, documentVersion, helperOwner: scope };
      parameters.set(node.parameterIndex, entry);
      roots.push(entry);
      visible.push(entry);
      return;
    }
    const parent = byIndex.get(node.parent);
    const owner = nodes[node.parent];
    if (!stageRoot && node.parent != null && (!parent || parent.collapsed)) return;
    if (!syntax && (parent?.node.uniform || defines(parent?.node))) return;
    if (!syntax && node.kind === "comment" && hasCode && !node.diagnostics && !layout.positions[node.key]) return;
    if (!syntax && !node.diagnostics && !node.macroInvocation && parent) {
      if (owner.kind === "declarator" && types.has(index)) return;
      if (wrappers.has(node.kind) || (node.kind === "parenthesized_expression" && children.get(index)?.length === 1)) {
        byIndex.set(index, parent);
        return;
      }
      if (node.kind === "assignment_operator" || owner.kind === "field_expression" || node.kind === "function_declarator"
          || (owner.kind === "function_call" && node === children.get(node.parent).find(child => child.kind !== "comment"))
          || (owner.kind === "declarator" && node.kind === "identifier" && !node.socket?.input)) return;
    }
    // The return socket belongs to the outer expression, even when
    // compact mode folds several pairs of parentheses around it.
    let operand = node;
    while (!syntax && nodes[operand.parent]?.kind === "parenthesized_expression"
        && children.get(operand.parent)?.length === 1 && !nodes[operand.parent].diagnostics) {
      operand = nodes[operand.parent];
    }
    const [category, title] = describe(node, children.get(index) || [], !syntax);
    const entry = {
      node, category, title, uniform: syntax ? undefined : node.uniform, builtin: syntax ? undefined : node.builtin, children: [], depth: parent ? parent.depth + 1 : 0,
      stageOutput: operand.socket?.boundary ? operand.socket.stage : undefined,
      parentId: parent?.node.id, collapsed: index !== scope && collapsed.has(node.key), index: visible.length,
      sourceIndex: index, documentVersion, callee: nodes[node.callee]?.function,
    };
    if (!syntax && defines(node)) {
      if (node.macroType) entry.output = node.macroType;
      const value = node.parameters?.join(", ") ?? children.get(index).at(-1).label;
      entry.family = "Macro · " + (value.length > 18 ? value.slice(0, 17) + "…" : value);
    }
    if (!syntax && node.socket?.love) {
      const op = operations?.get(node.socket.love[0]);
      if (op) {
        entry.love = op;
        entry.title = op.title;
        entry.category = "Input";
        entry.family = "LÖVE · " + op.love.type;
        // Share a card within a block, retaining every operand's own ID.
        if (!node.diagnostics && !node.annotation && !layout.positions[node.key]) {
          const key = node.socket.block + ":" + op.id;
          entry.engine = engineInputs.get(key);
          if (entry.engine) entry.reference = true;
          else engineInputs.set(key, entry);
        }
      }
    }
    if (!syntax && focus?.function?.helper) {
      const lhs = node.kind === "assignment_expression" && children.get(index)?.[0];
      const out = lhs && focus.function.ports[lhs.parameterIndex];
      if (node.kind === "return_statement" || out?.role === "out") {
        entry.family = "Subgraph output";
        entry.category = "Output";
        entry.title = node.kind === "return_statement" ? "Return · " + focus.function.output : out.name + " · " + out.type;
        entry.helperOwner = scope;
        entry.boundary = "helper";
      }
    }
    (parent ? parent.children : roots).push(entry);
    byIndex.set(index, entry);
    visible.push(entry);
  });

  // A simple generated split has one source card. Its local declaration
  // and type wrappers must not insert an extra tree before the consumer.
  // Follow resolved bindings only. Syntax mode retains the full declaration.
  const splits = [];
  if (!syntax) {
    for (const read of visible) {
      if (read.node.kind !== "field_expression" || read.node.diagnostics) continue;
      const [base, field] = children.get(read.sourceIndex) || [];
      const producer = byIndex.get(base?.socket?.binding);
      if (!producer || read.node.socket?.flow?.[0] !== base?.socket?.binding || producer.split || !/^tuaWire[0-9]+$/.test(base.label)
          || !sourceOutputs(producer.node).some(p => p.id === field?.label)) continue;
      const declaration = byIndex.get(producer.node.parent);
      if (declaration?.node.kind !== "local_declaration" || declaration.node.diagnostics
          || declaration.collapsed || producer.node.diagnostics || producer.collapsed
          || layout.positions[declaration.node.key] || producer.node.uniformSource != null) continue;
      const type = producer.node.socket?.type;
      if (!["vec2", "vec3", "vec4"].includes(type)) continue;
      const literal = producer.builtin?.title === "Vector " + type?.at(-1)
        && producer.children.every(c => c.node.numeric && !c.node.diagnostics);
      if (!literal && (producer.node.kind !== "identifier" || producer.node.parameterIndex != null)) continue;
      if (declaration.children.length !== 1 || declaration.children[0] !== producer) continue;
      const parent = byIndex.get(declaration.node.parent);
      if (!parent || !parent.children.includes(declaration)) continue;
      parent.children = parent.children.filter(c => c !== declaration);
      declaration.omit = true;
      producer.parentId = undefined;
      producer.title = "Split " + type[0].toUpperCase() + type.slice(1);
      producer.category = "Vector";
      producer.split = true;
      splits.push(producer);
    }
  }

  // Name simple locals without turning the spelling of their type into
  // sockets. A call or shared constant can carry its own result name.
  if (!syntax) {
    for (const entry of visible) {
      if (entry.node.kind !== "local_declaration" || entry.omit || entry.collapsed
          || entry.node.diagnostics || entry.children.length !== 1) continue;
      const value = entry.children[0];
      // Parentheses keep their source range and binding even when their
      // card is folded into the operation inside them.
      let init = value.sourceIndex;
      while (nodes[nodes[init].parent]?.kind === "parenthesized_expression"
          && children.get(nodes[init].parent)?.length === 1 && !keep.has(nodes[init].parent)) {
        init = nodes[init].parent;
      }
      const initializer = nodes[init];
      const parts = children.get(initializer.parent);
      if (nodes[initializer.parent]?.kind !== "declarator") continue;
      const name = declarationName(parts, initializer);
      if (!name) continue;
      entry.title = name;
      entry.category = "Input";
      entry.family = "Local";
      entry.output = parts[0].label;
      const owner = byIndex.get(entry.node.parent);
      if (!owner?.node.function || value.node.diagnostics) continue;
      const pinned = layout.positions[entry.node.key];
      const slot = owner.children.indexOf(entry);
      if (slot < 0) continue;
      const [from, channel] = value.node.socket?.flow || [];
      const coordinate = coordinates.get(from);
      if (coordinate && channel !== "out" && entry.output === "float" && !value.node.annotation && !layout.positions[value.node.key] && !value.collapsed) {
        if (!pinned) coordinate.aliases.push({ node: entry.node, value: value.node, channel, name });
        if (!pinned && !coordinate.expanded) {
          owner.children.splice(slot, 1);
          entry.omit = value.omit = true;
          locals.set(value.sourceIndex, { origin: coordinate, channel });
          continue;
        }
        // The declaration is the visible card. The initializer is the
        // checked source that lets the planner reuse its local name.
        entry.outputSource = value.node;
      }
      const calculation = value.node.kind === "binary_expression" && initializer.socket?.input;
      if (pinned || !(calculation || value.node.numeric || value.love || value.builtin || value.callee || value.node.parameters || value.node.wire?.name)) {
        if (initializer.socket?.input) entry.outputSource = initializer;
        locals.set(init, { origin: entry });
        continue;
      }
      if (init !== value.sourceIndex) value.outputSource = initializer;
      locals.set(init, value.love
        ? { origin: value.engine || value, channel: value.node.socket.love[1] }
        : { origin: value });
      owner.children[slot] = value;
      entry.omit = true;
      value.parentId = owner.node.id;
      value.declaration = entry.node;
      if (initializer.socket?.local != null && !value.love) value.resultName = name;
      if (!value.love) {
        value.resultType = entry.output;
        value.resultLabel = name + " · " + entry.output;
      }
    }
    // A stage with an explicit output already has a destination. Its block
    // is not another operation consuming every statement in the function.
    for (const stage of [...roots]) {
      if (!["effect", "position"].includes(stage.node.function?.name) || stage.node.diagnostics
          || layout.positions[stage.node.key] || !stage.children.some(child =>
            child.node.kind === "return_statement" && child.children.some(c => c.stageOutput))) continue;
      roots.splice(roots.indexOf(stage), 1, ...stage.children);
      for (const child of stage.children) child.parentId = undefined;
      stage.omit = true;
    }
  }

  // A focused single-return helper already has its name in the switcher.
  // Keep its input and output boundaries readable beside the palette.
  const root = roots.find(entry => entry.sourceIndex === scope);
  const boundary = !syntax && root?.node.function && !root.node.diagnostics
    && root.children.length === 1 && root.children[0].node.kind === "return_statement";
  if (boundary && ["position", "effect"].includes(root.node.function.name)) {
    const output = root.children[0];
    roots[roots.indexOf(root)] = output;
    visible.splice(visible.indexOf(root), 1);
    output.parentId = undefined;
    output.title = root.node.function.name === "effect" ? "Pixel color" : "Vertex position";
  }
  const vertical = boundary && roots[0] === root && roots.length === 1 && root.node.function.parameter && visible.length <= 10;
  if (vertical) {
    visible.shift();
    roots[0] = root.children[0];
    roots[0].parentId = undefined;
    roots[0].title = "Return float";
    for (const entry of visible) {
      entry.vertical = true;
      if (entry.node.kind === "identifier" && entry.node.label === root.node.function.parameter) {
        entry.title = entry.node.label + " · float";
      }
    }
  }

  if (!syntax && root?.node.function?.helper && !root.node.diagnostics && roots.includes(root)) {
    roots.splice(roots.indexOf(root), 1, ...root.children);
    for (const child of root.children) child.parentId = undefined;
    visible.splice(visible.indexOf(root), 1);
  }

  // Give each operand a distinct socket, even where two arguments share a value.
  let edges = [];
  const dependencies = [];
  for (const entry of visible) {
    const { node } = entry;
    if (entry.omit) continue;
    entry.ports = [];
    const boundary = entry.children.find(child => child.stageOutput);
    if (boundary && !syntax) {
      entry.title = boundary.stageOutput === "pixel" ? "Fragment Output" : "Vertex Output";
      entry.boundary = boundary.stageOutput;
    }
    entry.handles = [handle("source", null, portY)];
    if (entry.split && (!entry.children.length || entry.children.length === 1 && entry.children[0].node.numeric)) {
      // Keep the vector input after committing a draft. A broadcast literal
      // remains editable on the same row as the typed input handle.
      const type = node.socket.type;
      const scalar = entry.children[0];
      if (scalar) scalar.inline = true;
      entry.children = [];
      entry.ports.push({ id: node.id, input: node, type, y: portY, label: "XYZW".slice(0, Number(type.at(-1))),
        inline: !!scalar, scalar: scalar?.node });
      entry.handles.push(handle("target", node.id, portY));
    }
    // A local's number keeps the declaration's input, so a wire can replace it.
    if (node.numeric && entry.declaration && node.socket?.input) {
      entry.ports.push({ id: node.id, input: node, type: node.socket.type, y: portY, label: "In", inline: true });
      entry.handles.push(handle("target", node.id, portY));
    } else if (node.wire && node.expressionInput && (node.numeric || node.kind === "bool_literal")) {
      entry.handles.push(handle("target", node.id, portY));
    }
    const signature = !syntax && entry.callee?.inputs?.length === entry.children.length && (entry.children.length > 1 || entry.callee?.ports?.length)
      ? entry.callee : undefined;
    if (signature) {
      entry.output = signature.output;
      const operation = operations?.get(signature.operation);
      if (operation) {
        entry.title = operation.title;
        entry.family = operation.category;
        entry.outputLabel = operation.outputs[0].label;
      }
      const template = templates.get(signature.name);
      if (!operation && template) {
        entry.title = template.name;
        entry.family = template.category;
      }
    }
    const grouped = !signature && entry.children.length > 8 && !entry.children.some(child => child.node.wire?.binding != null || child.node.wire && child.node.expressionInput);
    const components = entry.builtin && componentLabels(entry.builtin.title,
      entry.children.map(({ node }) => node.socket?.type || node.wire?.scalar));
    for (const [index, child] of entry.children.entries()) {
      const input = child.node;
      if (signature?.ports?.[index]?.role === "out" ||
          (entry.boundary === "helper" && node.kind === "assignment_expression" && index === 0)) {
        child.reference = true;
        continue;
      }
      const argument = !input.diagnostics && parameters.get(input.parameterIndex);
      const result = !syntax && !input.diagnostics && input.resultSource && byIndex.get(input.resultSource[0]);
      const local = !syntax && focus?.function?.helper && !input.diagnostics && input.kind === "identifier"
        && input.uniformSource == null && !nodes[input.socket?.binding]?.results?.length
        && byIndex.get(input.socket?.binding);
      const [from, handleId] = input.socket?.flow || [];
      const direct = coordinates.get(from);
      const localRoute = locals.get(from);
      const route = syntax || input.diagnostics || input.annotation || layout.positions[input.key] || input.wire?.binding != null || input.resultSource
        ? undefined : direct ? { origin: direct, channel: handleId } : localRoute && { ...localRoute, channel: localRoute.channel || (handleId !== "out" ? handleId : undefined) };
      const origin = child.engine || argument || result || route?.origin || local;
      const engine = child.love || route?.origin.love;
      const sourceHandle = child.love ? input.socket.love[1] : route?.channel;
      if (origin?.coordinate) origin.anchor ??= child;
      if (origin) {
        child.reference = true;
        if (argument) argument.anchor ??= child;
        origin.depth = Math.max(origin.depth, child.depth);
        dependencies.push([origin, entry]);
      }
      const uniform = !syntax && !input.diagnostics && byIndex.get(input.uniformSource);
      const binding = byIndex.get(input.wire?.binding);
      const linked = !syntax && binding?.node.wire?.name;
      const inline = Boolean((entry.builtin || signature || node.parameters) && input.numeric && !input.annotation && !input.diagnostics && !input.macroInvocation);
      if (inline) child.inline = true;
      if (uniform) {
        child.reference = true;
        uniform.anchor ??= child;
        uniform.depth = Math.max(uniform.depth, child.depth);
      }
      if (linked) binding.depth = Math.max(binding.depth, entry.depth + 1);
      const socket = grouped ? "body" : input.id;
      if (!grouped || index === 0) {
        const y = portY + entry.ports.length * rowHeight;
        entry.handles.push(handle("target", socket, y));
        const type = input.socket?.type || signature?.inputTypes?.[index] || (entry.builtin?.title === "Texel"
          ? ["Image", "vec2", "float"][index] : input.wire?.scalar);
        if (type && input.kind === "identifier" && !linked && !uniform) child.output = type;
        entry.ports.push({ id: socket, y, input, linked, inline, type,
          reason: node.parameters && input.sealed ? entry.title + " does not use " + node.parameters[index] + " exactly once, so only its value can be edited here." : undefined,
          label: grouped ? "Body" : entry.boundary === "helper" ? "Value" : entry.boundary ? (entry.boundary === "pixel" ? "Color" : "Pos") : components?.[index] || entry.builtin?.inputs[index] || node.parameters?.[index] || operations?.get(signature?.operation)?.inputs[index]?.label || signature?.inputs[index] || entry.callee?.parameter || portLabel(node.kind, index) });
      }
      if (inline) continue;
      if (engine) {
        const port = entry.ports.find(p => p.id === socket);
        const channel = engine.outputs.find(p => p.id === sourceHandle);
        if (port && channel) port.connection = { source: engine.title, channel: channel.label };
      }
      if (route?.channel && !engine) {
        if (!origin.coordinate) origin.channels = true;
        else if (route.channel === "rgb") origin.rgb = true;
        const port = entry.ports.find(p => p.id === socket);
        if (port) port.connection = { source: origin.title, channel: route.channel.toUpperCase() };
      }
      // A channel read of a shared vector maps to its own output handle.
      const field = input.kind === "field_expression" && children.get(child.sourceIndex);
      const base = field ? field[0] : input;
      const producer = !syntax && !input.diagnostics && byIndex.get(base?.socket?.binding);
      const channel = field ? field.at(-1).label : "out";
      const shared = producer?.split && !origin && !linked && from === base?.socket?.binding
        && sourceOutputs(producer.node).some(port => port.id === channel);
      if (shared) {
        producer.channels = true;
        if (field && producer.node.kind === "identifier" && !producer.split) {
          const type = producer.node.socket.type;
          producer.title = "Split " + type[0].toUpperCase() + type.slice(1);
          producer.category = "Vector";
        }
        if (field) {
          const port = entry.ports.find(p => p.id === socket);
          if (port) port.connection = { source: producer.title, channel: channel.toUpperCase() };
          producer.destination ??= { owner: entry, input: socket, operand: child };
        }
        child.reference = true;
        producer.depth = Math.max(producer.depth, entry.depth + 1);
      }
      edges.push({
        ...(sourceHandle ? { sourceHandle } : result ? { sourceHandle: input.resultSource[1] ? "result" + input.resultSource[1] : "out" }
          : shared ? { sourceHandle: channel } : !syntax && input.results?.length ? { sourceHandle: "out" } : {}),
        id: input.id, source: origin ? origin.node.id : shared ? producer.node.id : uniform ? uniform.node.id : linked ? binding.node.id : input.id, target: node.id, targetHandle: socket,
        className: engine ? "shared engine" : route?.origin.coordinate ? "shared coordinate" : shared && field ? "shared channel" : uniform ? "uniform" : linked || shared || origin ? "shared" : input.expressionInput ? "expression" : "structure",
      });
    }
    if (entry.builtin || signature || node.parameters) entry.children = entry.children.filter(child => !child.inline);
    entry.hasColor = !syntax && !entry.collapsed && node.control?.parts.length >= 3;
    entry.hasMask = !syntax && node.numeric && node.control?.ty === "float" && [0, 1].includes(Number(node.label));
    entry.height = (entry.hasColor || entry.hasMask ? 30 : 0) + portY + 20 + Math.max(0, entry.ports.length - 1) * rowHeight;
    if (vertical) {
      const output = entry.handles[0];
      Object.assign(output, { position: "bottom", x: width / 2 - 6, y: entry.height - 6 });
      if (entry === roots[0]) entry.handles.shift();
      entry.ports.forEach((port, i) => {
        port.x = width * (i + 1) / (entry.ports.length + 1);
        const socket = entry.handles.find(h => h.type === "target" && h.id === port.id);
        Object.assign(socket, { position: "top", x: port.x - 6, y: -6 });
      });
    }
  }
  for (const entry of visible) {
    if (entry.omit || entry.reference || entry.inline) continue;
    const source = entry.outputSource || entry.node;
    const type = source.socket?.type || source.uniform?.type;
    const vector = !syntax && !entry.love && !entry.coordinate && !entry.split && !(entry.node.results?.length > 1)
      && (source.socket?.input || source.socket?.local != null || source.uniform || source.kind === "parameter_declaration")
      && /^vec[234]$/.test(type);
    if (vector) {
      entry.outputs = [{ id: "out", type, label: entry.outputLabel || type }, ...vectorChannels(type)];
    } else if (!entry.love && !entry.coordinate && !entry.channels && (syntax || !entry.node.results?.length)) continue;
    entry.outputs ??= entry.coordinate ? parameterOutputs(entry.node) : entry.love?.outputs || sourceOutputs(entry.outputSource || entry.node);
    if (entry.rgb) entry.outputs.push({ id: "rgb", label: "RGB", type: "vec3" });
    if (entry.split || entry.coordinate) entry.outputs.push(entry.outputs.shift());
    entry.handles.shift();
    entry.outputs.forEach((port, i) => entry.handles.push(handle("source", port.id, portY + rowHeight * i)));
    entry.height = Math.max(entry.height, channelHeight(entry.outputs.length) + (entry.hasColor ? 30 : 0));
  }
  if (!syntax && scope == null && varyings.length) {
    edges = require("./stage-wires").stageWires(visible, edges, nodes, varyings, keep);
  }
  // A later consumer can move a call left after its own inputs were
  // visited. Propagate the final column back through its named inputs.
  for (const [source, consumer] of dependencies.reverse()) {
    source.depth = Math.max(source.depth, consumer.depth + 1);
  }
  let next = 0;
  function place(entry, minimumDepth = 0) {
    const { children } = entry;
    // A second consumer can move its producer to a deeper column.
    // Keep that producer's operands to its left, never under its card.
    const depth = Math.max(minimumDepth, entry.depth);
    // A shared extern occupies the column of its leftmost hidden read.
    if (entry.reference && entry.node.uniformSource != null) {
      const uniform = byIndex.get(entry.node.uniformSource);
      if (uniform) uniform.depth = Math.max(uniform.depth, depth);
    }
    const top = next;
    for (const child of children) place(child, depth + 1);
    const y = children.length ? (children[0].origin.y + children.at(-1).origin.y) / 2 : next;
    entry.origin = { x: -depth * (width + 60), y: Math.round(Math.max(top, y)) };
    // Interpolation replaces a whole assignment. Its hidden tree must
    // not move the following statements down when the wire is committed.
    next = entry.omit && entry.node.kind === "assignment_expression" ? top
      : Math.max(next, entry.origin.y + entry.height + 24);
  }
  function stack(entry) {
    entry.children.forEach(stack);
    const x = entry.children.length
      ? (entry.children[0].origin.x + entry.children.at(-1).origin.x) / 2
      : next++ * (width + 28);
    const y = entry.children.length
      ? Math.max(...entry.children.map(child => child.origin.y + child.height)) + 64 : 0;
    entry.origin = { x, y };
  }
  for (const entry of roots) {
    if (entry.anchor) continue;
    if (vertical) stack(entry);
    else place(entry);
  }
  for (const entry of roots) {
    if (entry.anchor) entry.origin = { x: -entry.depth * (width + 60), y: entry.anchor.origin.y };
  }
  function card(entry) {
    const { node, origin, height, handles } = entry;
    const offset = node.key && layout.positions[node.key];
    entry.canPosition = Boolean(node.key && (canSaveLayout || entry.uniform || entry.coordinate || entry.helperOwner != null && node.kind === "parameter_declaration"));
    return {
      id: node.id, type: "shader", width, height, handles, measured: { width, height },
      position: { x: origin.x + (offset?.x || 0), y: origin.y + (offset?.y || 0) },
      draggable: entry.canPosition || node.socket?.moveInput != null,
      data: entry,
    };
  }
  const flowNodes = visible.filter(entry => {
    if (entry.omit || entry.inline || entry.reference || entry.split || entry.coordinate) return false;
    const binding = byIndex.get(entry.node.wire?.binding);
    return !binding?.node.wire?.name || syntax;
  }).map(card);
  // Keep the established automatic slots for read coordinates. Extra
  // palette inputs use the stage as a fixed reference for their offsets,
  // so placing them in a different order cannot reflow earlier drops.
  // Manual offsets must not recompute a neighbour's automatic origin.
  const automaticCards = () => flowNodes.map(n => ({ ...n, position: n.data.origin }));
  for (const entry of coordinates.values()) {
    const owner = byIndex.get(entry.node.socket.owner);
    const automatic = entry.node.socket.type === "vec2" && (entry.anchor || entry.aliases.length);
    const receiver = !layout.positions[entry.node.key] && receivers.get(entry.node.id);
    if (!automatic && !receiver && !layout.positions[entry.node.key]) continue;
    const first = owner.children[0] || owner;
    const target = { position: first.origin, data: first };
    entry.origin = automatic ? inputPosition(automaticCards(), target, undefined, entry.height)
      : { x: first.origin.x - width - 60, y: first.origin.y };
    const item = card(entry);
    // Keep the canonical origin for a later manual drag, even while the
    // transient card is positioned beside its draft or preview receiver.
    if (!automatic && receiver) {
      item.position = inputPosition([...flowNodes, ...draftNodes], receiver, undefined, entry.height);
    }
    flowNodes.push(item);
  }
  for (const entry of splits) {
    const { owner, input, operand } = entry.destination || {};
    const target = flowNodes.find(n => n.data === owner);
    // Keep the replaced operand's slot occupied for placement, just as it
    // was when the Inspector positioned the draft before the drop.
    entry.origin = target ? inputPosition([...automaticCards(), { ...card(operand), position: operand.origin }],
      { ...target, position: target.data.origin }, input, entry.height, true)
      : { x: -width, y: next };
    flowNodes.push(card(entry));
  }
  // Small expressions and focused helpers keep their existing tree layout.
  if (!syntax && !vertical && flowNodes.some(item => item.data.boundary === "pixel" || item.data.boundary === "vertex")
      && flowNodes.filter(item => item.data.resultName).length >= 4) {
    arrangeCalculations(flowNodes, edges);
  }
  flowNodes.forEach((item, index) => { item.data.index = index; });
  const model = { nodes: flowNodes, edges };
  require("./stage-layout").stageRegions(model, { nodes, scope, syntax, foldedStages }, reveal);
  return model;
}

module.exports = { projectFlow, canLink, width, portY, inputPosition, placementHeight, freePosition };
