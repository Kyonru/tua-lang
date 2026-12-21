"use strict";

function evidenceAtSource(source, identifier) {
  if (!source?.verified || source.stale || !identifier || !/^[A-Za-z_][A-Za-z0-9_]*$/.test(identifier)) return undefined;
  const active = source.lines?.find(line => line.active);
  const declaration = source.lines?.find(line => line.number <= active?.number &&
    new RegExp("^\\s*local\\s+" + identifier + "\\s*(?::[^=]+)?=\\s*nil\\s*(?:--.*)?$").test(line.text));
  return declaration ? `Line ${declaration.number} initializes ${identifier} to nil in the compiled revision.` : undefined;
}

function explainNil(message, source) {
  const match = /attempt to (index|call) (?:(local|global|field|upvalue|method) ['"]([^'"\n]{1,80})['"] \()?(?:a )?nil(?: value)?\)?/i.exec(message);
  if (!match) return undefined;
  const [, operation, kind, name] = match;
  const subject = name ? `The ${kind} '${name}'` : "A value";
  const indexing = operation === "index";
  const summary = indexing ? `${subject} is nil at a table or object access.` : `${subject} is nil at a function call.`;
  const simple = name && ["local", "global", "upvalue"].includes(kind) && /^[A-Za-z_][A-Za-z0-9_]*$/.test(name);
  const action = indexing
    ? simple ? `Initialize ${name} before accessing its fields. If absence is expected, guard the access with if ${name} ~= nil then … end.`
      : "Inspect the owning table and initialize the missing value before indexing it. If absence is expected, guard the access."
    : simple ? `Check where ${name} is assigned or imported and whether initialization has run. For an optional callback, check type(${name}) == "function" before calling it.`
      : "Check the receiver, method spelling, module import, and initialization order. Verify that the callable value exists.";
  const observed = kind === "local" ? evidenceAtSource(source, name) : undefined;
  return { summary, action, ...(observed ? { evidence: observed } : {}) };
}

function explainArguments(message, source) {
  const detailed = /bad argument #?(\d+) to ['"]([^'"\n]{1,100})['"]\s*\(([^\n()]{1,140}) expected, got ([^\n()]{1,80})\)/i.exec(message);
  if (detailed) {
    const [, number, name, expected, actual] = detailed;
    return {
      summary: `Argument ${number} to ${name} has type ${actual}. The function expects ${expected}.`,
      action: `Inspect argument ${number} at the call. Supply a ${expected} value, or handle ${actual} before calling ${name}.`,
      api: name.startsWith("love.") || !!(source?.verified && source.lines?.some(line => line.active && /\blove\./.test(line.text))),
    };
  }
  if (/bad argument #?\d+|expected .* got|expected .*got/i.test(message)) {
    return {
      summary: "A function received a value outside its expected argument contract.",
      action: "Open the call and compare the argument values with the function signature. Check optional values and required conversions.",
      api: !!(source?.verified && source.lines?.some(line => line.active && /\blove\./.test(line.text))),
    };
  }
}

function explainModule(message) {
  const match = /module ['"]([^'"\n]{1,200})['"] not found/i.exec(message);
  if (match) {
    const name = match[1];
    const stem = /^[A-Za-z0-9_.]+$/.test(name) ? name.replace(/\./g, "/") : undefined;
    return {
      summary: `Lua could not load the module '${name}'.`,
      action: stem
        ? `Check the require spelling and casing. Look for ${stem}.tua, ${stem}.luau, ${stem}.lua or an init module under the project source root, and verify the build includes it.`
        : "Check the require path, project source root, filename casing, and emitted build files.",
    };
  }
  if (/module .*not found|no field package\.preload/i.test(message)) {
    return { summary: "Lua could not resolve a required module.", action: "Check the require path and casing, then verify the file is included in the build." };
  }
}

function explainTest(message) {
  const comparison = /Passed in:\s*([^\n]{1,160})\s*\nExpected:\s*([^\n]{1,160})/i.exec(message);
  if (comparison) return {
    summary: `The assertion expected ${comparison[2].trim()}, but received ${comparison[1].trim()}.`,
    action: "Inspect the assertion and the values produced by the code under test. Check whether the implementation or the expected test value needs to change.",
  };
  return { summary: "A unit test failed.", action: "Open the failing assertion or error line. Run the test again after correcting the cause and compare its result in Test Explorer." };
}

function explainConsoleEntry(entry, source) {
  if (!entry || entry.severity !== "error") return undefined;
  // Use the first error message, not incidental words in lower stack frames.
  const message = (entry.failure === "test" ? entry.raw : entry.text || entry.raw || "").slice(0, 16000);
  const nil = explainNil(message, source);
  if (nil) return nil;
  const argument = explainArguments(message, source);
  if (argument) return argument;
  const module = explainModule(message);
  if (module) return module;
  if (/attempt to perform arithmetic|arithmetic on .*value/i.test(message)) {
    const operand = /(?:local|global|field|upvalue) ['"]([^'"\n]{1,80})['"] \(a(?:n)? ([^\n()]{1,40}) value\)/i.exec(message);
    return {
      summary: operand ? `Arithmetic received ${operand[1]} as a ${operand[2]} value.` : "An arithmetic operand has an unexpected type.",
      action: "Inspect the operands at the failing expression. Initialize missing numeric values or convert numeric text explicitly if that is the intended input.",
    };
  }
  if (/shader.*(?:error|failed)|(?:error|failed).*shader/i.test(message)) return {
    summary: "Shader creation or compilation reported a failure.",
    action: "Read the shader compiler message and inspect its reported stage and line. Review Problems for GLSL diagnostics, then check uniform types and target graphics capabilities.",
    api: true,
  };
  if (/failed to start|could not (?:start|launch)|spawn .*ENOENT|executable.*not found/i.test(message)) return {
    summary: "The game or tool could not be started.",
    action: "Check the command shown in the session, the configured LÖVE or Tua executable, and whether that executable can run from a terminal.",
  };
  if (/cannot open|could not open|file not found|no such file/i.test(message)) return {
    summary: "A requested file or resource could not be opened.",
    action: "Inspect the referenced filename and exact casing. Verify that the asset exists relative to the game directory and is copied into the build.",
    api: !!(source?.verified && source.lines?.some(line => line.active && /\blove\./.test(line.text))),
  };
  if (entry.failure === "test") return explainTest(message);
  if (/assertion failed|assertion failure/i.test(message)) return {
    summary: "An assertion evaluated to false or nil.",
    action: "Inspect the assertion condition and the values supplied by its caller. Correct the violated assumption or handle the invalid input explicitly.",
  };
  return {
    summary: entry.failure ? "The runtime reported a failure." : "The captured output contains an error message.",
    action: "Review the original message and mapped stack frames. Inspect the relevant values in a paused debug session.",
  };
}

module.exports = { explainConsoleEntry };
