"use strict";

const { OutputLines } = require("./output-lines");
const { parseStructuredLog } = require("./structured-log");
const { runtimeOutputLocation, sourceStampFor } = require("./runtime-output-location");

function captureDebugOutput(activity, owner, debug, cwd, maps, stamps) {
  const streams = new Map();
  let exceptions = 0;
  const session = owner.activitySession;
  if (session) session.debugSessionId = debug.id;
  function output(line, metadata) {
    const record = parseStructuredLog(line);
    const location = runtimeOutputLocation(line, cwd, maps, metadata.source, metadata.line, record);
    activity?.output(session, line, {
      stream: metadata.stream, location, record, sourceStamp: sourceStampFor(location, stamps),
    });
  }
  function flush() {
    for (const stream of streams.values()) stream.reader.finish();
    streams.clear();
  }
  function message(event) {
    if (event.type !== "event") return;
    const body = event.body || {};
    if (event.event === "exited") {
      owner.exitCode = Number.isInteger(body.exitCode) ? body.exitCode : undefined;
      return;
    }
    if (event.event === "continued") {
      if (session?.phase === "exception") activity?.update(session, "running");
      return;
    }
    if (event.event === "stopped" && body.reason === "exception") {
      flush();
      const requestId = ++exceptions;
      const correlation = "exception:" + requestId;
      activity?.output(session, body.description || body.text || "Debugger paused on an exception.", {
        stream: "console", severity: "error", failure: "exception", correlation,
      });
      activity?.update(session, "exception");
      if (typeof debug.customRequest === "function" && Number.isInteger(body.threadId)) {
        Promise.resolve().then(() => debug.customRequest("stackTrace", {
          threadId: body.threadId, startFrame: 0, levels: 20,
        })).then(response => {
          if (!session?.active || session.phase !== "exception" || exceptions !== requestId) return;
          const frames = (response?.stackFrames || []).slice(0, 20).map(frame => {
            const text = frame.name + (frame.source?.path ? " — " + frame.source.path + ":" + frame.line : "");
            const location = runtimeOutputLocation(text, cwd, maps, frame.source?.path, frame.line);
            return { text, location, sourceStamp: sourceStampFor(location, stamps) };
          });
          if (frames.length) activity?.output(session, "Exception call stack", {
            stream: "console", severity: "error", failure: "exception", correlation,
            frames, location: frames.find(frame => frame.location)?.location,
            sourceStamp: frames.find(frame => frame.location)?.sourceStamp,
          });
        }).catch(() => {});
      }
      return;
    }
    if (event.event !== "output" || typeof body.output !== "string") return;
    const stream = body.category || "stdout";
    const metadata = { stream, source: body.source?.path, line: body.line };
    let state = streams.get(stream);
    if (state && (state.metadata.source !== metadata.source || state.metadata.line !== metadata.line)) {
      state.reader.finish();
      state = undefined;
    }
    if (!state) {
      state = { metadata, reader: new OutputLines(line => output(line, metadata)) };
      streams.set(stream, state);
    }
    state.reader.write(body.output);
  }
  return { message, flush };
}

module.exports = { captureDebugOutput };
