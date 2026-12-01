let sourceView = null,
  sourceGeneration = 0;
function returnToResults(focus = true) {
  sourceGeneration++;
  if (!sourceView) return;
  const saved = sourceView;
  sourceView = null;
  saved.list.close();
  byId("source-content").hidden = byId("source-tools").hidden = true;
  byId("result-content").hidden = byId("results-tools").hidden = false;
  saved.results.list.active = true;
  scrollArea.scrollTop = saved.top;
  scrollArea.scrollLeft = saved.left;
  saved.results.list.schedule();
  if (focus)
    requestAnimationFrame(() =>
      saved.results.list.nodes.get(saved.index)?.focus({ preventScroll: true }),
    );
}
async function openSource(view, group, line, index) {
  const token = ++sourceGeneration;
  const position = {
    top: scrollArea.scrollTop,
    left: scrollArea.scrollLeft,
    index,
    results: view,
  };
  const cache = view.cache;
  const read = (start) =>
    cache.get(`source:${token}:${group.id}:${start}`, () =>
      invoke("get_source_window", {
        jobId: view.id,
        sourceId: group.id,
        anchorLine: start + 1,
        before: 0,
        after: PAGE - 1,
      }),
    );
  try {
    const start = Math.floor((line - 1) / PAGE) * PAGE;
    const target = (await read(start))[line - 1 - start];
    if (results !== view || token !== sourceGeneration || sourceView) return;
    view.list.active = false;
    byId("result-content").hidden = byId("results-tools").hidden = true;
    byId("source-content").hidden = byId("source-tools").hidden = false;
    byId("source-title").textContent = group.path.split(/[\\/]/).pop();
    byId("source-location").textContent = group.path + " · " + (target.location || ("第 " + line + " 行"));
    const list = new VirtualList(byId("source-lines"), async (i) => {
      const start = Math.floor(i / PAGE) * PAGE;
      const rows = await read(start);
      const el = lineElement(rows[i - start], view.names);
      if (i + 1 === line) el.classList.add("is-marked");
      return el;
    });
    sourceView = { ...position, list, sourceId: group.id };
    list.reset(group.totalLines);
    list.renderWindow();
    list.jump(Math.max(0, line - 4));
    byId("return-to-results").focus({ preventScroll: true });
  } catch (err) {
    if (results === view && token === sourceGeneration)
      byId("status").textContent = String(err);
  }
}
byId("return-to-results").onclick = () => returnToResults();

byId("open-external").onclick = async () => {
  const view = sourceView;
  if (!view) return;
  try {
    await invoke("open_source_file", {jobId: view.results.id, sourceId: view.sourceId});
  } catch (err) {
    if (sourceView === view) byId("status").textContent = String(err);
  }
};
