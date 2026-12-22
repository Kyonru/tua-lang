"use strict";

const vscode = require("vscode");
const { loadPortraits } = require("./media");
const { loadAudioSample, resolveAudio, voiceRecordings } = require("./recordings");
const { readMetadata, applyProposals, voiceAssociationProposal } = require("../localization/metadata");
const { localizationMetadataSnapshot } = require("../localization/rename");
const { fontResources, fontPaths, addFontRoots } = require("./fonts");
const { projectLayoutForUri } = require("../editor/project-layout");
const { COMMANDS } = require("../constants");
const { isStaleDocumentResponse } = require("../shared/documents");
const { openLocationMessage } = require("../shared/locations");
const { ensureExperimentalPreviewEnabled } = require("../shared/preview-gate");
const { createVisiblePreviewRefresh } = require("../shared/visible-preview-refresh");
const { previewGraphAssets, previewGraphRoot } = require("../shared/preview-graph/assets");

const { dialoguePreviewHtml, DEFAULT_MOCK } = require("./presentation");
const { normalizeLayout, routeLayoutKey } = require("./graph-layout");

function changedSource(document, edits) {
  const changes = edits.map(edit => {
    const { start, end } = edit.range;
    const range = new vscode.Range(start.line, start.character, end.line, end.character);
    const position = "Line " + (start.line + 1) + (end.line === start.line ? "" : "–" + (end.line + 1));
    return { before: position + "\n" + (document.getText(range) || "(insert)"),
      after: position + "\n" + (edit.newText || "(remove)") };
  });
  return { before: changes.map(change => change.before).join("\n\n"), after: changes.map(change => change.after).join("\n\n") };
}

function registerDialoguePreview({ configurationTarget, getClient, extensionUri, workspaceState, onPreview, editFonts }) {
  let panel;
  let document;
  let sequence = 0;
  let renderedVersion;
  let renderedModel;
  let renderedAuthoringContracts;
  let typographyModel;
  let typographySpeakers = [];
  let renderedRoutes = [];
  let externalRoutes = [];
  let renderedSections = [];
  let renderedDocumentIdRange;
  let pendingEntry;
  let appliedSection;
  let projectEntriesAvailable = false;
  let watcher;
  let sourceDeleted = false;
  let mockDraft;
  let mockDefaults = DEFAULT_MOCK;
  let appliedMock;
  let selectedLocale;
  let graphLayout = [];
  let graphProposal;
  let clipboard;
  let clipboardSerial = 0;
  let proposalSerial = 0;
  let castSerial = 0;
  let castCancellation;
  let portraitCache = new Map();
  let portraitSerial = 0;
  let voiceLibrarySerial = 0;
  let voiceLibraryCancellation;
  let voiceLibraryCapture;
  let voiceAuditionSerial = 0;
  const layoutKey = () => "tua.dialogue.layout:" + document.uri.toString();
  const saveLayout = async value => {
    graphLayout = normalizeLayout(value);
    await workspaceState?.update(layoutKey(), graphLayout);
  };
  const postProposal = data => panel?.webview.postMessage({ type: "dialogueGraphProposal", ...data });
  async function clipboardStatus(error, copied = false) {
    const current = document;
    const capture = clipboard;
    if (!current) return;
    let compatible = !!capture;
    if (capture && capture.uri !== current.uri.toString()) {
      try {
        const layout = await projectLayoutForUri(current.uri, getClient);
        compatible = layout?.configDirectory === capture.root;
      } catch { compatible = false; }
    }
    if (current !== document || capture !== clipboard) return;
    return panel?.webview.postMessage({ type: "dialogueClipboard", uri: current.uri.toString(), kind: compatible ? capture.kind : undefined,
      count: compatible ? capture.items.length : 0, unavailable: capture && !compatible ? "Copied content belongs to another dialogue project." : undefined, error, copied });
  }
  async function copyDialogue(message) {
    const serial = ++clipboardSerial;
    const current = document;
    const version = current?.version;
    if (!current || version !== renderedVersion) return clipboardStatus("Refresh the dialogue before copying.");
    try {
      const source = current.getText();
      if (Buffer.byteLength(source) > 1024 * 1024) throw new Error("Dialogue clipboard exceeds 1 MiB.");
      if (!Array.isArray(message.items) || !message.items.length || message.items.length > 100 || !message.items.every(item => typeof item === "string")) throw new Error("Select content to copy.");
      const kind = message.kind;
      const origin = renderedSections.find(section => section.label === message.section);
      const requested = new Set(message.items);
      const items = kind === "sections" ? renderedSections.filter(section => requested.has(section.label)).map(section => section.label) :
        kind === "lines" ? (origin?.lines || []).filter(line => requested.has(line.id)).map(line => line.id) : [];
      if (items.length !== requested.size || items.length > (kind === "sections" ? 40 : 100)) throw new Error("Select available sections or lines to copy.");
      const layout = await projectLayoutForUri(current.uri, getClient);
      if (serial !== clipboardSerial) return;
      if (!layout || current !== document || version !== current.version || version !== renderedVersion) throw new Error("Dialogue changed before copying.");
      const decorations = kind === "sections" ? items.map(label => {
        const section = renderedSections.find(section => section.label === label);
        const row = graphLayout.find(row => row.key === section.layoutKey);
        return { color: row?.color, group: row?.group };
      }) : [];
      clipboard = { kind, items, origin: origin?.label, uri: current.uri.toString(), root: layout.configDirectory, source, decorations };
      return clipboardStatus(undefined, true);
    } catch (error) { if (serial === clipboardSerial) return clipboardStatus(String(error.message || error)); }
  }
  function markPending() {
    renderedVersion = undefined;
    graphProposal = undefined;
    proposalSerial += 1;
    cancelCastLibrary();
    portraitSerial++;
    portraitCache.clear();
    cancelVoiceLibrary();
    if (renderedModel && panel && document) {
      void panel.webview.postMessage({ type: "dialoguePreviewFreshness", uri: document.uri.toString() });
    }
  }
  function cancelCastLibrary() {
    castSerial++;
    castCancellation?.cancel();
    castCancellation?.dispose();
    castCancellation = undefined;
  }
  async function loadCastLibrary(message) {
    const current = document;
    const version = current?.version;
    const client = getClient();
    cancelCastLibrary();
    const serial = castSerial;
    if (!current) return;
    const post = result => panel?.webview.postMessage({ type: "dialogueCastLibrary", uri: current.uri.toString(), request: message.request, ...result });
    if (!client || renderedVersion !== version || !Number.isSafeInteger(message.offset) || message.offset < 0) {
      return post({ error: "Refresh the dialogue and try the cast library again." });
    }
    const cancellation = new vscode.CancellationTokenSource();
    castCancellation = cancellation;
    try {
      const result = await client.sendRequest("tua/dialogueProject", {
        textDocument: { uri: current.uri.toString() }, documentVersion: version,
        characterLibrary: { offset: message.offset },
      }, cancellation.token);
      if (serial !== castSerial || current !== document || current.version !== version || renderedVersion !== version) return;
      if (result?.documentVersion !== version || !Array.isArray(result.casts)) throw new Error("The compiler returned an invalid cast library.");
      await post({ page: result });
    } catch (error) {
      if (serial === castSerial && current === document) await post({ error: String(error.message || error) });
    } finally {
      if (castCancellation === cancellation) {
        castCancellation = undefined;
        cancellation.dispose();
      }
    }
  }
  async function loadCharacterPortrait(message) {
    const current = document;
    const version = current?.version;
    const model = renderedModel;
    const serial = ++portraitSerial;
    if (!current || renderedVersion !== version || !Number.isSafeInteger(message.request)) return;
    const post = result => {
      if (serial === portraitSerial && current === document && current.version === version &&
          renderedVersion === version && renderedModel === model) {
        return panel?.webview.postMessage({ type: "dialogueCharacterPortrait", uri: current.uri.toString(), request: message.request, ...result });
      }
    };
    const speaker = typographySpeakers.find(candidate => candidate.id === message.speaker);
    const expression = message.expression && speaker?.expressions?.find(candidate => candidate.name === message.expression);
    const portrait = message.expression ? expression?.portrait : speaker?.portrait;
    if (!portrait) return post({ portraitIssue: "No resolved portrait asset" });
    let cached = portraitCache.get(portrait);
    if (!cached) {
      const existing = renderedSections.slice(0, 200).flatMap(section => section.lines.slice(0, 100)).find(line => line.character?.portrait === portrait)?.character;
      cached = existing?.portraitUri || existing?.portraitIssue
        ? Promise.resolve({ portraitUri: existing.portraitUri, portraitIssue: existing.portraitIssue })
        : (async () => {
            const layout = await projectLayoutForUri(current.uri, getClient);
            const mapping = vscode.workspace.getConfiguration("tua", current.uri).get("dialogue.preview.portraits", {});
            const character = { portrait };
            await loadPortraits({ sections: [{ lines: [{ character }] }] }, layout?.sourceDirectory, mapping);
            return { portraitUri: character.portraitUri, portraitIssue: character.portraitIssue };
          })();
      // At most four 2 MiB images for the editor's on-demand cache.
      if (portraitCache.size >= 4) portraitCache.delete(portraitCache.keys().next().value);
      portraitCache.set(portrait, cached);
    }
    try {
      await post(await cached);
    } catch (error) {
      await post({ portraitIssue: String(error.message || error) });
    }
  }
  function cancelVoiceLibrary() {
    voiceLibrarySerial++;
    voiceAuditionSerial++;
    voiceLibraryCapture = undefined;
    voiceLibraryCancellation?.cancel();
    voiceLibraryCancellation?.dispose();
    voiceLibraryCancellation = undefined;
  }
  function voiceRequestIsCurrent(current, version, model) {
    return current === document && current.version === version && renderedVersion === version && renderedModel === model;
  }
  async function loadVoiceLibrary(message) {
    const current = document;
    const version = current?.version;
    const model = renderedModel;
    const client = getClient();
    cancelVoiceLibrary();
    const serial = voiceLibrarySerial;
    if (!current || !client || renderedVersion !== version || !Number.isSafeInteger(message.request)) return;
    const post = result => {
      if (serial === voiceLibrarySerial && voiceRequestIsCurrent(current, version, model)) {
        return panel?.webview.postMessage({ type: "dialogueVoiceLibrary", uri: current.uri.toString(), request: message.request, ...result });
      }
    };
    const prefix = typeof message.prefix === "string" ? message.prefix : "";
    if (Buffer.byteLength(prefix) > 256) return post({ error: "Cue search exceeds 256 bytes." });
    const cancellation = new vscode.CancellationTokenSource();
    voiceLibraryCancellation = cancellation;
    try {
      const page = await client.sendRequest("tua/dialogueProject", {
        textDocument: { uri: current.uri.toString() }, documentVersion: version,
        voiceLibrary: { prefix, includeAudio: message.includeAudio === true },
      }, cancellation.token);
      if (serial !== voiceLibrarySerial || !voiceRequestIsCurrent(current, version, model)) return;
      if (page?.documentVersion !== version || typeof page.root !== "string" ||
          !Array.isArray(page.authored) || !Array.isArray(page.audio) || !Array.isArray(page.locales)) {
        throw new Error("The compiler returned an invalid voice library.");
      }
      let recordings = [];
      try {
        const store = await readMetadata(page.root);
        recordings = voiceRecordings(store.associations, prefix, typeof message.lineId === "string" ? message.lineId : "");
      } catch (error) {
        page.recordingError = String(error.message || error);
      }
      if (serial !== voiceLibrarySerial || !voiceRequestIsCurrent(current, version, model)) return;
      voiceLibraryCapture = { request: message.request, current, version, model, page, recordings };
      await post({ page: { ...page, recordings, recordingsTruncated: recordings.length === 2048 } });
    } catch (error) {
      await post({ error: String(error.message || error) });
    } finally {
      if (voiceLibraryCancellation === cancellation) {
        voiceLibraryCancellation = undefined;
        cancellation.dispose();
      }
    }
  }
  async function voiceRecordingAction(message, reuse = false) {
    const capture = voiceLibraryCapture;
    const serial = ++voiceAuditionSerial;
    const current = document;
    const version = current?.version;
    const model = renderedModel;
    if (!current || renderedVersion !== version || !Number.isSafeInteger(message.request)) return;
    const post = result => {
      if (serial === voiceAuditionSerial && voiceRequestIsCurrent(current, version, model)) {
        return panel?.webview.postMessage({ type: "dialogueVoiceRecording", uri: current.uri.toString(), request: message.request, ...result });
      }
    };
    try {
      if (!capture || capture.request !== message.libraryRequest || capture.current !== current ||
          capture.version !== version || capture.model !== model) throw new Error("Refresh the recording list first.");
      const root = vscode.Uri.parse(capture.page.root).fsPath;
      if (!Number.isSafeInteger(message.index) || message.index < 0) throw new Error("Select a recording.");
      if (message.kind === "audio") {
        const item = capture.page.audio[message.index];
        if (reuse || !item?.asset || item.cue !== message.cue) throw new Error("This audio cue has no unambiguous local asset.");
        const layout = await projectLayoutForUri(current.uri, getClient);
        if (!layout?.sourceDirectory) throw new Error("The source directory is unavailable.");
        return await post({ audioUri: await loadAudioSample(layout.sourceDirectory, item.asset, root) });
      }
      const recording = capture.recordings[message.index];
      if (!recording || recording.cue !== message.cue) throw new Error("Select a matching locale recording.");
      const store = await readMetadata(capture.page.root);
      const records = Object.hasOwn(store.associations, recording.id) ? store.associations[recording.id] : undefined;
      const actual = records && Object.hasOwn(records, recording.locale) ? records[recording.locale] : undefined;
      if (actual?.cue !== recording.cue || actual?.path !== recording.path) throw new Error("The recording association changed. Refresh the list.");
      if (!reuse) return await post({ audioUri: await loadAudioSample(root, recording.path) });
      const line = renderedSections.slice(0, 200).flatMap(section => section.lines.slice(0, 100)).find(line => line.id === message.lineId);
      if (line?.presentation?.voice?.cue !== recording.cue || !capture.page.locales.includes(recording.locale)) {
        throw new Error("Apply the line's voice cue and choose a configured locale before reusing a recording.");
      }
      await resolveAudio(root, recording.path);
      if (!voiceRequestIsCurrent(current, version, model) || voiceLibraryCapture !== capture) throw new Error("The dialogue changed. Refresh the recording list.");
      await applyProposals(capture.page.root, [voiceAssociationProposal(store, line.id, recording.locale, { cue: recording.cue, path: recording.path })]);
      await post({ reused: true });
    } catch (error) {
      await post({ error: String(error.message || error) });
    }
  }
  async function proposeGraphEdit(edit) {
    if (!document || renderedVersion !== document.version) return postProposal({ error: "Source changed. Refresh the preview and retry." });
    const client = getClient();
    if (!client) return postProposal({ error: "Start the Tua language server first." });
    const current = document;
    const version = current.version;
    const before = current.getText();
    const serial = ++proposalSerial;
    graphProposal = undefined;
    try {
      let decorations;
      if (edit.kind === "pasteClipboard") {
        const copied = clipboard;
        if (!copied || copied.kind !== edit.content) throw new Error("Copy compatible dialogue content first.");
        const layout = await projectLayoutForUri(current.uri, getClient);
        if (!layout || layout.configDirectory !== copied.root) throw new Error("Paste into a dialogue in the same Tua project.");
        if (copied.kind === "sections") {
          edit = { kind: "pasteSections", source: copied.source, labels: copied.items, sameDocument: copied.uri === current.uri.toString() };
          decorations = copied.decorations;
        } else {
          edit = { kind: "pasteLines", source: copied.source, origin: copied.origin, ids: copied.items, section: edit.section, before: edit.before };
        }
      }
      const dialogueMetadata = await localizationMetadataSnapshot(getClient, current);
      if (serial !== proposalSerial || current !== document || current.version !== version) return;
      const response = await client.sendRequest("tua/dialogueGraphEdit", {
        textDocument: { uri: current.uri.toString() }, documentVersion: version, edit, dialogueMetadata,
      });
      if (serial !== proposalSerial || current !== document || current.version !== version || renderedVersion !== version) return;
      if (response?.documentVersion !== version || typeof response.proposedText !== "string" || !Array.isArray(response.edits)) throw new Error("The compiler returned an invalid graph proposal.");
      if (response.proposedText === before) return postProposal({ error: "The source is already up to date." });
      const route = edit.kind === "editRoute" ? renderedRoutes[edit.route] : undefined;
      const resetRouteKey = route && route.target !== edit.target ? route.key : undefined;
      graphProposal = { id: serial, document: current, version, before, after: response.proposedText, edits: response.edits, edit, resetRouteKey, decorations, reviewBaselines: response.reviewBaselines };
      await postProposal({ id: serial, ...changedSource(current, response.edits), reviewCount: response.reviewBaselines?.length || 0 });
    } catch (error) {
      if (serial === proposalSerial && current === document) await postProposal({ error: String(error.message || error) });
    }
  }
  async function formatWritingDraft(message) {
    const current = document;
    const version = current?.version;
    const model = renderedModel;
    const preview = message.preview === true;
    const post = result => panel?.webview.postMessage({
      type: preview ? "dialogueDraftPreview" : "dialogueFormatDraft", uri: current?.uri.toString(), request: message.request, ...result,
    });
    if (!Number.isSafeInteger(message.request) || typeof message.text !== "string" ||
        message.text.length > 65536 || (!preview && typeof message.format !== "string") ||
        !Number.isSafeInteger(message.start) || !Number.isSafeInteger(message.end) ||
        message.start < 0 || message.end < message.start || message.end > message.text.length) {
      return post({ error: "Select a valid fragment of dialogue text." });
    }
    if (!current || renderedVersion !== version) return post({ error: "Source changed. Refresh the preview and retry." });
    const client = getClient();
    if (!client) return post({ error: "Start the Tua language server first." });
    const isCurrent = () => current === document && current.version === version &&
      renderedVersion === version && renderedModel === model;
    try {
      const result = await client.sendRequest("tua/dialogueFormatDraft", {
        textDocument: { uri: current.uri.toString() }, documentVersion: version,
        text: message.text, start: message.start, end: message.end, format: message.format, value: message.value,
        preview, field: ["choice", "reason"].includes(message.field) ? message.field : "line",
      });
      if (!isCurrent()) return;
      if (preview) {
        if (result?.documentVersion !== version || !Array.isArray(result.runs) || !Array.isArray(result.activeFormats)) {
          throw new Error("The compiler returned an invalid draft preview.");
        }
        return post({ runs: result.runs, activeFormats: result.activeFormats });
      }
      if (result?.documentVersion !== version || !Number.isSafeInteger(result.start) ||
          !Number.isSafeInteger(result.end) || result.start < 0 || result.end < result.start ||
          result.end > message.text.length || typeof result.text !== "string" ||
          message.text.length - (result.end - result.start) + result.text.length > 65536) {
        throw new Error("The compiler returned an invalid formatting edit.");
      }
      await post({ start: result.start, end: result.end, text: result.text });
    } catch (error) {
      if (isCurrent()) await post({ error: String(error.message || error) });
    }
  }
  async function applyGraphEdit(id) {
    const proposal = graphProposal;
    if (!proposal || proposal.id !== id || proposal.document !== document ||
        proposal.version !== document.version || document.getText() !== proposal.before) {
      return postProposal({ error: "The proposed edit is stale. Preview it again." });
    }
    graphProposal = undefined;
    try {
      const client = getClient();
      if (!client) throw new Error("Start the Tua language server first.");
      // Recheck project identities against the latest captured overlays as a
      // different script could have claimed a generated ID during review.
      const dialogueMetadata = await localizationMetadataSnapshot(getClient, proposal.document);
      const checked = await client.sendRequest("tua/dialogueGraphEdit", {
        textDocument: { uri: proposal.document.uri.toString() },
        documentVersion: proposal.version, edit: proposal.edit, dialogueMetadata,
      });
      const currentMetadata = await localizationMetadataSnapshot(getClient, proposal.document);
      if (proposal.document !== document || document.version !== proposal.version ||
          document.getText() !== proposal.before || checked?.proposedText !== proposal.after || JSON.stringify(currentMetadata) !== JSON.stringify(dialogueMetadata) || JSON.stringify(checked.reviewBaselines) !== JSON.stringify(proposal.reviewBaselines)) {
        throw new Error("The project changed. Preview the source edit again.");
      }
      const replacement = new vscode.WorkspaceEdit();
      for (const edit of proposal.edits) {
        const { start, end } = edit.range;
        replacement.replace(document.uri, new vscode.Range(start.line, start.character, end.line, end.character), edit.newText);
      }
      if (checked.reviewBaselines?.length) {
        const store = await readMetadata(checked.productionRoot);
        if (store.data && Object.hasOwn(store.data, "reviewed") && (!store.data.reviewed || typeof store.data.reviewed !== "object" || Array.isArray(store.data.reviewed))) {
          throw new Error("Repair the localization review metadata before editing translated text.");
        }
        const reviewed = { ...store.reviewed };
        let changed = false;
        for (const baseline of checked.reviewBaselines) {
          const previous = Object.hasOwn(reviewed, baseline.key) ? reviewed[baseline.key] : {};
          if (!previous || typeof previous !== "object" || Array.isArray(previous)) throw new Error("Repair localization review metadata for " + baseline.key + ".");
          const next = { ...previous };
          for (const locale of baseline.locales) if (!Object.hasOwn(next, locale)) {
            Object.defineProperty(next, locale, { value: baseline.source, enumerable: true, writable: true, configurable: true });
            changed = true;
          }
          Object.defineProperty(reviewed, baseline.key, { value: next, enumerable: true, writable: true, configurable: true });
        }
        if (changed) {
          const text = JSON.stringify({ ...store.data, schemaVersion: 1, associations: store.associations, reviewed }, null, 2) + "\n";
          if (store.source === undefined) {
            replacement.createFile(store.uri, { overwrite: false, ignoreIfExists: false });
            replacement.insert(store.uri, new vscode.Position(0, 0), text);
          } else {
            const metadata = await vscode.workspace.openTextDocument(store.uri);
            if (metadata.getText() !== store.source) throw new Error("Localization metadata changed. Review the source edit again.");
            replacement.replace(store.uri, new vscode.Range(metadata.positionAt(0), metadata.positionAt(store.source.length)), text);
          }
        }
      }
      if (proposal.document !== document || document.version !== proposal.version || document.getText() !== proposal.before) throw new Error("Dialogue changed. Review the source edit again.");
      if (!await vscode.workspace.applyEdit(replacement)) throw new Error("Could not apply the source edit.");
      if (proposal.document !== document) return;
      const applied = proposal.edit.kind.startsWith("paste") ? { kind: proposal.edit.kind } : proposal.edit;
      if (["addControlSection", "addSection"].includes(applied.kind)) appliedSection = applied.label;
      await panel?.webview.postMessage({ type: "dialogueGraphApplied", edit: applied });
      if (proposal.edit.kind === "pasteSections" && checked.pastedSections?.length) {
        const added = checked.pastedSections.map((section, index) => ({ key: section.layoutKey, ...proposal.decorations?.[index] }));
        await saveLayout([...graphLayout, ...added]);
        pendingEntry = checked.pastedSections[0].label;
      }
      if (proposal.resetRouteKey && graphLayout.some(row => row.key === proposal.resetRouteKey)) {
        await saveLayout(graphLayout.filter(row => row.key !== proposal.resetRouteKey));
      }
      if (Array.isArray(checked.layoutChanges) && checked.layoutChanges.length) {
        const aliases = new Map(checked.layoutChanges.map(change => [change.before, change.after]));
        const migrated = graphLayout.filter(row => aliases.has(row.key)).map(row => ({ ...row, key: aliases.get(row.key) }));
        await saveLayout([...graphLayout, ...migrated]);
      }
      if (proposal.edit.kind === "renameSection") {
        const previous = "label:" + proposal.edit.section;
        const next = "label:" + proposal.edit.label;
        const renamed = graphLayout.flatMap(row => {
          if (row.key === previous) return [{ ...row, key: next }];
          if (row.routing && row.key.endsWith(":" + previous)) {
            return [{ ...row, key: row.key.slice(0, -previous.length) + next }];
          }
          return [];
        });
        if (renamed.length) await saveLayout([...graphLayout, ...renamed]);
      }
      await render();
    } catch (error) {
      await postProposal({ error: String(error.message || error) });
    }
  }
  async function applyCharacterColor(speaker, color) {
    const current = document;
    const version = renderedVersion;
    const client = getClient();
    const status = error => panel?.webview.postMessage({ type: "dialogueColorStatus", error });
    if (!client || !current || version !== current.version) return status("Refresh the dialogue before editing its character.");
    try {
      const result = await client.sendRequest("tua/dialogueColorEdit", {
        textDocument: { uri: current.uri.toString() }, documentVersion: version, speaker, color,
      });
      if (current !== document || current.version !== version || result?.documentVersion !== version) throw new Error("The dialogue has changed.");
      const target = await vscode.workspace.openTextDocument(vscode.Uri.parse(result.uri));
      if (target.getText() !== result.source || current !== document || current.version !== version) {
        throw new Error("The character module has changed; refresh and retry.");
      }
      const range = new vscode.Range(result.edit.range.start.line, result.edit.range.start.character, result.edit.range.end.line, result.edit.range.end.character);
      const change = new vscode.WorkspaceEdit();
      change.replace(target.uri, range, result.edit.newText);
      if (!await vscode.workspace.applyEdit(change)) throw new Error("Could not edit the character module.");
      await status();
      await render();
    } catch (error) { await status(String(error.message || error)); }
  }
  const showMessage = (message, issues = [], version) => {
    renderedVersion = version;
    renderedModel = undefined;
    graphProposal = undefined;
    proposalSerial += 1;
    if (panel && document) panel.webview.html = dialoguePreviewHtml(panel.webview, document.uri.toString(), null, message, { draft: mockDraft }, undefined, "flow", [], version, { issues });
  };
  const render = async (retries = 3) => {
    const client = getClient();
    if (!panel || !document) return;
    const current = ++sequence;
    let requestedDocument = document;
    if (!renderedModel) showMessage("Reading dialogue…");
    if (!client) return showMessage("The Tua language server is not running. Start it, then reload.");
    if (sourceDeleted && !document.isDirty) return showMessage("Dialogue file was deleted. Recreate it or open another dialogue.");
    try {
      if (document.isClosed) {
        const reopened = await vscode.workspace.openTextDocument(document.uri);
        if (current !== sequence || client !== getClient()) return;
        document = reopened;
        requestedDocument = reopened;
      }
      const params = { textDocument: { uri: document.uri.toString() } };
      if (appliedMock !== undefined) params.mockContext = appliedMock;
      if (selectedLocale !== undefined) params.locale = selectedLocale;
      let response = await client.sendRequest("tua/dialoguePreview", params);
      if (current !== sequence || client !== getClient()) return;
      if (isStaleDocumentResponse(response, requestedDocument)) {
        response = await client.sendRequest("tua/dialoguePreview", params);
      }
      if (current !== sequence || client !== getClient()) return;
      if (isStaleDocumentResponse(response, requestedDocument)) {
        return showMessage("Source changed during analysis. Reload after synchronization.");
      }
      if (!response?.preview) return showMessage("Repair the dialogue source to restore Flow. Check Problems for all diagnostics.", response?.issues || [], response?.documentVersion);
      const paths = fontPaths(response.preview.typography).filter(Boolean);
      const hasPortraits = response.preview.sections.some(section => section.lines.some(line => line.character?.portrait));
      if (paths.length || hasPortraits) {
        const layout = await projectLayoutForUri(document.uri, getClient);
        if (paths.length) {
          const resources = await fontResources(panel.webview, layout?.sourceDirectory, paths);
          if (current !== sequence || client !== getClient() || isStaleDocumentResponse(response, requestedDocument)) return;
          response.preview.typography.resources = resources;
          addFontRoots(panel.webview, resources, extensionUri ? [previewGraphRoot(extensionUri)] : []);
        }
        if (hasPortraits) {
          const mapping = vscode.workspace.getConfiguration("tua", document.uri).get("dialogue.preview.portraits", {});
          await loadPortraits(response.preview, layout?.sourceDirectory, mapping);
          if (current !== sequence || client !== getClient() || isStaleDocumentResponse(response, requestedDocument)) return;
        }
      } else if (typographyModel?.resources?.length) {
        addFontRoots(panel.webview, [], extensionUri ? [previewGraphRoot(extensionUri)] : []);
      }
      typographyModel = response.preview.typography;
      typographySpeakers = response.preview.authoringSpeakers || [];
      renderedVersion = response.documentVersion;
      renderedRoutes = response.preview.routes.map(route => {
        const section = response.preview.sections[route.section];
        return { target: route.target, key: section && routeLayoutKey(section, route) };
      });
      externalRoutes = response.preview.routes.map(route => route.external);
      renderedSections = response.preview.sections;
      renderedAuthoringContracts = response.preview.authoringContracts;
      renderedDocumentIdRange = response.preview.documentIdRange;
      projectEntriesAvailable = !!response.preview.documentId && Array.isArray(response.preview.projectEntries);
      onPreview?.(requestedDocument, response);
      const nextDefaults = typeof response.preview.defaultMock === "string" ? response.preview.defaultMock : DEFAULT_MOCK;
      if (mockDraft === undefined || mockDraft === mockDefaults) mockDraft = nextDefaults;
      mockDefaults = nextDefaults;
      const unsupportedMock = params.mockContext !== undefined && !("mock" in response.preview);
      const unsupportedText = response.preview.mock && !("text" in response.preview.mock);
      const mockError = response.mockError || (unsupportedMock
        ? "This compiler does not support mock evaluation. Update Tua, then reload."
        : unsupportedText ? "This compiler supports condition probes only. Update Tua for text previews." : undefined);
      const model = JSON.stringify([document.uri.toString(), response.preview, response.initialView, mockDraft, appliedMock, mockError]);
      if (renderedModel !== model || pendingEntry || appliedSection) {
        renderedModel = model;
        portraitSerial++;
        portraitCache.clear();
        cancelVoiceLibrary();
        graphProposal = undefined;
        proposalSerial += 1;
        panel.webview.html = dialoguePreviewHtml(panel.webview, document.uri.toString(), response.preview, undefined,
          { draft: mockDraft, applied: appliedMock, error: mockError }, previewGraphAssets(panel.webview, extensionUri), response.initialView, graphLayout, renderedVersion, { initialSection: pendingEntry, appliedSection });
        pendingEntry = undefined;
        appliedSection = undefined;
      } else {
        await panel.webview.postMessage({ type: "dialoguePreviewFreshness", uri: document.uri.toString(), version: renderedVersion });
      }
    } catch (error) {
      if (current !== sequence || client !== getClient()) return;
      // Project indexing and overlay synchronization can invalidate an
      // otherwise current request. Retry after the normal refresh interval
      // while preserving the sequence guard for edits and document switches.
      if (retries > 0 && (error?.code === -32801 || error?.code === -32800)) {
        await new Promise(resolve => setTimeout(resolve, 180));
        if (current !== sequence || client !== getClient()) return;
        if (panel?.visible === false) return refresh.schedule();
        return render(retries - 1);
      }
      showMessage(`Could not read dialogue. Reload to retry. ${error instanceof Error ? error.message : String(error)}`);
    }
  };
  const refresh = createVisiblePreviewRefresh(() => panel, render, 180);
  const command = vscode.commands.registerCommand(COMMANDS.previewDialogue, async (options) => {
    const active = vscode.window.activeTextEditor?.document;
    if (!active || active.languageId !== "tdialogue") {
      vscode.window.showWarningMessage("Open a .tdialogue file to preview its conversation.");
      return;
    }
    if (!(await ensureExperimentalPreviewEnabled(configurationTarget, "Tua dialogue previews"))) return;
    if (document?.uri.toString() !== active.uri.toString()) {
      cancelCastLibrary();
      renderedModel = undefined;
      mockDraft = undefined;
      mockDefaults = DEFAULT_MOCK;
      appliedMock = undefined;
      selectedLocale = undefined;
      sourceDeleted = false;
      graphLayout = normalizeLayout(workspaceState?.get("tua.dialogue.layout:" + active.uri.toString(), []));
      graphProposal = undefined;
      projectEntriesAvailable = false;
      appliedSection = undefined;
    }
    document = active;
    pendingEntry = typeof options?.section === "string" ? options.section : undefined;
    refresh.cancel();
    if (!panel) {
      panel = vscode.window.createWebviewPanel("tuaDialoguePreview", "Tua Dialogue Preview", vscode.ViewColumn.Beside, {
        enableScripts: true, retainContextWhenHidden: true, localResourceRoots: extensionUri ? [previewGraphRoot(extensionUri)] : [],
      });
      watcher = vscode.workspace.createFileSystemWatcher("**/*.{tdialogue,tua,luau,lua,png,jpg,jpeg,webp,ttf,otf,TTF,OTF,toml}");
      const onDiskChange = (uri, deleted) => {
        if (uri.toString() !== document?.uri.toString()) {
          if (!/\.(tua|luau|lua|png|jpe?g|webp|ttf|otf|toml)$/i.test(uri.toString()) && !(projectEntriesAvailable && /\.tdialogue$/i.test(uri.toString()))) return;
          sequence += 1;
          markPending();
          refresh.schedule();
          return;
        }
        sourceDeleted = deleted;
        if (document.isDirty) return;
        sequence += 1;
        markPending();
        if (panel?.visible && deleted) showMessage("Dialogue file was deleted. Recreate it or open another dialogue.");
        refresh.schedule();
      };
      watcher.onDidChange(uri => onDiskChange(uri, false));
      watcher.onDidCreate(uri => onDiskChange(uri, false));
      watcher.onDidDelete(uri => onDiskChange(uri, true));
      panel.webview.onDidReceiveMessage(message => {
        if (message?.command === "reload") {
          renderedModel = undefined;
          return render();
        }
        if (message?.uri !== document?.uri.toString()) return;
        if (message.command === "locale" && typeof message.locale === "string" && message.locale.length <= 128) {
          selectedLocale = message.locale;
          return render();
        }
        if (message.command === "dialogueFonts" && editFonts && typographyModel && renderedVersion === document.version) {
          const uri = document.uri;
          return editFonts(uri, typographyModel, typographySpeakers).then(changed => {
            if (changed && document?.uri.toString() === uri.toString()) return render();
          }).catch(error => vscode.window.showErrorMessage(String(error.message || error)));
        }
        if (message.command === "newDialogue") {
          return vscode.commands.executeCommand(COMMANDS.newDialogue, document.uri).then(created => {
            if (created) return vscode.commands.executeCommand(COMMANDS.previewDialogue);
          }).catch(error => vscode.window.showErrorMessage(String(error.message || error)));
        }
        if (message.command === "export") return vscode.commands.executeCommand(COMMANDS.exportDialogue, document.uri);
        if (message.command === "playtest") {
          if (renderedVersion !== document.version) return;
          const section = renderedSections.find(section => section.label === message.section);
          return vscode.commands.executeCommand(COMMANDS.playtestDialogue, document.uri, section ? { entry: section.label, locale: selectedLocale, mock: appliedMock, viewColumn: panel.viewColumn } : undefined);
        }
        if (message.command === "dialogueProblems") return vscode.commands.executeCommand("workbench.actions.view.problems");
        if (message.command === "dialogueCopy") return copyDialogue(message);
        if (message.command === "dialogueClipboardQuery") return clipboardStatus();
        if (message.command === "dialogueProject") return vscode.commands.executeCommand(COMMANDS.showDialogueProject, document.uri);
        if (message.command === "dialogueLocalization") {
          if (renderedVersion !== document.version) return;
          const id = renderedSections.flatMap(section => section.lines).flatMap(line => [line.id, ...line.choices.flatMap(choice => [choice.id, choice.reasonId])]).find(id => id && id === message.id);
          return vscode.commands.executeCommand(COMMANDS.showLocalizationExplorer, document.uri, { key: id, locale: selectedLocale, viewColumn: panel.viewColumn });
        }
        if (message.command === "dialogueRecordingExport") return vscode.commands.executeCommand(COMMANDS.exportDialogue, document.uri, { recordings: true, viewColumn: panel.viewColumn });
        if (message.command === "dialogueExternal") {
          const target = externalRoutes[message.index];
          if (renderedVersion !== document.version || !target?.uri) return;
          const open = openLocationMessage({ command: "openLocation", uri: target.uri, range: target.range }, { besidePanel: panel });
          return message.flow ? open.then(() => vscode.commands.executeCommand(COMMANDS.previewDialogue, { section: target.label })) : open;
        }
        if (message.command === "dialogueRename") {
          if (renderedVersion !== document.version) return;
          const range = message.documentId ? renderedDocumentIdRange : renderedSections.find(section => section.label === message.section)?.range;
          if (range) return openLocationMessage({ command: "openLocation", uri: document.uri.toString(), range }, { besidePanel: panel })
            .then(() => vscode.commands.executeCommand("editor.action.rename"));
          return;
        }
        if (message.command === "dialogueContractSource") {
          if (renderedVersion !== document.version || !["actions", "events"].includes(message.registry)) return;
          const location = renderedAuthoringContracts?.[message.registry]?.find(item => item.name === message.name)?.location;
          if (location?.uri && location.range) return openLocationMessage({ command: "openLocation", ...location }, { besidePanel: panel });
          return;
        }
        if (message.command === "dialogueLayout") return saveLayout(message.layout);
        if (message.command === "dialogueCastLibrary") return loadCastLibrary(message);
        if (message.command === "dialogueCastCancel") return cancelCastLibrary();
        if (message.command === "dialogueCreateCast") {
          return vscode.commands.executeCommand(COMMANDS.createDialogueContract, document.uri, "Dialogue characters")
            .catch(error => vscode.window.showErrorMessage(String(error.message || error)));
        }
        if (message.command === "dialogueGraphPropose") return proposeGraphEdit(message.edit);
        if (message.command === "dialogueFormatDraft") return formatWritingDraft(message);
        if (message.command === "dialogueCharacterPortrait") return loadCharacterPortrait(message);
        if (message.command === "dialogueVoiceLibrary") return loadVoiceLibrary(message);
        if (message.command === "dialogueVoiceAudition") return voiceRecordingAction(message);
        if (message.command === "dialogueVoiceReuse") return voiceRecordingAction(message, true);
        if (message.command === "dialogueVoiceLocalization") return vscode.commands.executeCommand(COMMANDS.showLocalizationExplorer, document.uri, { viewColumn: panel.viewColumn });
        if (message.command === "dialogueOpenSetup") return vscode.commands.executeCommand(COMMANDS.setupDialogue, document.uri);
        if (message.command === "dialogueGraphApply") return applyGraphEdit(message.proposal);
        if (message.command === "dialogueColorApply") return applyCharacterColor(message.speaker, message.color);
        if (message.command === "mockDraft" || message.command === "applyMock") {
          if (typeof message.text !== "string" || message.text.length > 65536) {
            if (message.command === "applyMock") {
              appliedMock = undefined;
              sequence += 1;
              showMessage("Mock input is too large. Use at most 64 KiB of JSON.");
            }
            return;
          }
          mockDraft = message.text;
          if (message.command === "applyMock") {
            appliedMock = mockDraft;
            return render();
          }
          return;
        }
        if (message.command === "clearMock") {
          appliedMock = undefined;
          return render();
        }
        if (renderedVersion === document?.version && message?.uri === document?.uri.toString()) return openLocationMessage(message, { besidePanel: panel });
      });
      panel.onDidDispose(() => {
        sequence += 1;
        panel = undefined;
        watcher?.dispose();
        watcher = undefined;
        sourceDeleted = false;
        document = undefined;
        mockDraft = undefined;
        mockDefaults = DEFAULT_MOCK;
        appliedMock = undefined;
        selectedLocale = undefined;
        markPending();
        renderedModel = undefined;
        refresh.cancel();
      });
      panel.onDidChangeViewState(() => refresh.onVisible());
    } else {
      panel.reveal(panel.viewColumn, false);
    }
    await render();
  });
  const changes = vscode.workspace.onDidChangeTextDocument(event => {
    if (event.document.uri.toString() !== document?.uri.toString()) {
      if ((["tua", "luau", "lua"].includes(event.document.languageId) || (projectEntriesAvailable && event.document.languageId === "tdialogue"))) {
        sequence += 1;
        markPending();
        refresh.schedule();
      }
      return;
    }
    sequence += 1;
    markPending();
    refresh.schedule();
  });
  const closes = vscode.workspace.onDidCloseTextDocument(closed => {
    if (closed.uri.toString() !== document?.uri.toString()) {
      if ((["tua", "luau", "lua"].includes(closed.languageId) || (projectEntriesAvailable && closed.languageId === "tdialogue"))) {
        sequence += 1;
        markPending();
        refresh.schedule();
      }
      return;
    }
    sequence += 1;
    markPending();
    refresh.schedule();
  });
  const configuration = vscode.workspace.onDidChangeConfiguration?.(event => {
    if (event.affectsConfiguration("tua.dialogue.preview.portraits", document?.uri)) {
      sequence += 1;
      markPending();
      refresh.schedule();
    }
  });
  return vscode.Disposable.from(command, changes, closes, ...(configuration ? [configuration] : []), { dispose() { sequence += 1; refresh.cancel(); panel?.dispose(); } });
}

module.exports = { dialoguePreviewHtml, registerDialoguePreview };
