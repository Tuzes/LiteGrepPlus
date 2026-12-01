const invoke = (cmd, args = {}) => window.__TAURI__.core.invoke(cmd, args);
function startSearch(request, demo, handler) {
  const channel = new window.__TAURI__.core.Channel();
  channel.onmessage = handler;
  return invoke("start_search", {
    request,
    demo,
    channel,
    retainJob: results?.id ?? null,
  });
}
async function loadLongRow(jobId, sourceId, preview) {
  async function collect(size, spans) {
    const decoder = new TextDecoder("utf-8", { fatal: true }),
      chunks = [];
    for (let offset = 0; offset < size;) {
      const chunk = new Uint8Array(
        await invoke("get_row_part", {
          jobId,
          sourceId,
          ordinal: preview.ordinal,
          offset,
          spans,
        }),
      );
      if (!chunk.length) throw Error("匹配行数据不完整");
      offset += chunk.length;
      chunks.push(decoder.decode(chunk, { stream: offset < size }));
    }
    return chunks.join("");
  }
  const [text, raw] = await Promise.all([
    collect(preview.textBytes, false),
    collect(preview.spanBytes, true),
  ]);
  const spans = JSON.parse(raw),
    offsets = new Map();
  for (const s of spans) {
    offsets.set(s.start, 0);
    offsets.set(s.end, 0);
  }
  let bytes = 0,
    units = 0;
  for (const char of text) {
    if (offsets.has(bytes)) offsets.set(bytes, units);
    const cp = char.codePointAt(0);
    bytes += cp <= 127 ? 1 : cp <= 2047 ? 2 : cp <= 65535 ? 3 : 4;
    units += char.length;
  }
  if (offsets.has(bytes)) offsets.set(bytes, units);
  for (const s of spans) {
    s.start = offsets.get(s.start);
    s.end = offsets.get(s.end);
  }
  return { lineNo: preview.lineNo, location: preview.location, text, spans };
}
