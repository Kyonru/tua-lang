"use strict";

const { StringDecoder } = require("node:string_decoder");

// Keep UTF-8 code points and CRLF together across pipe chunks. The limit
// bounds unterminated lines without discarding the remainder of the stream.
class OutputLines {
  constructor(emit, limit = 65536) {
    this.emit = emit;
    this.limit = limit;
    this.decoder = new StringDecoder("utf8");
    this.pending = "";
    this.trailingCR = false;
  }

  write(chunk) {
    const text = typeof chunk === "string" ? chunk : this.decoder.write(chunk);
    this.consume(text);
  }

  consume(text) {
    if (!text) return;
    if (this.trailingCR) {
      if (text.startsWith("\n")) text = text.slice(1);
      this.trailingCR = false;
    }
    if (text.endsWith("\r")) this.trailingCR = true;
    const lines = (this.pending + text.replace(/\r\n|\r/g, "\n")).split("\n");
    this.pending = lines.pop();
    for (const line of lines) this.emit(line);
    while (this.pending.length > this.limit) {
      let end = this.limit;
      const code = this.pending.charCodeAt(end - 1);
      if (code >= 0xd800 && code <= 0xdbff) end--;
      this.emit(this.pending.slice(0, end));
      this.pending = this.pending.slice(end);
    }
  }

  finish() {
    this.consume(this.decoder.end());
    if (this.pending) this.emit(this.pending);
    this.pending = "";
    this.trailingCR = false;
    this.decoder = new StringDecoder("utf8");
  }
}

module.exports = { OutputLines };
