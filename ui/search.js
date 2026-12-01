let generation = 0,
  running = null;
const runButton = byId("run-demo"),
  statusText = byId("status");
function buttonState(busy) {
  runButton.classList.toggle("running", busy);
  runButton.innerHTML = busy
    ? '<span class="spinner"></span><span>取消搜索</span>'
    : icon("search") + "<span>搜索</span>";
}
async function runSearch(demo = false) {
  if (running) {
    running.cancel = true;
    if (running.id) await invoke("cancel_search", { jobId: running.id });
    return;
  }
  const ctx = {
    generation: ++generation,
    id: null,
    seq: 0,
    cancel: false,
    groups: [],
  };
  const names = demo
    ? Object.keys(terms)
    : [
        ...new Set(
          flatten(keywords)
            .filter((n) => n.checked)
            .map((n) => n.name),
        ),
      ];
  function show(id) {
    if (ctx.view) return;
    returnToResults(false);
    results?.list.close();
    scrollArea.scrollTop = scrollArea.scrollLeft = 0;
    results = ctx.view = new Results(id, names, demo);
    results.list.reset(0);
    document.querySelector(".sample-label").hidden = !demo;
    for (const g of ctx.groups) results.applyBatch(g);
    ctx.groups = [];
  }
  const handle = (e) => {
    if (
      ctx.generation !== generation ||
      e.seq <= ctx.seq ||
      (ctx.id && e.jobId !== ctx.id)
    )
      return;
    ctx.id = e.jobId;
    ctx.seq = e.seq;
    if (
      !sourceView ||
      (e.kind === "terminal" && e.summary.status !== "cancelled")
    )
      show(e.jobId);
    if (e.group) {
      if (ctx.view) ctx.view.applyBatch(e.group);
      else ctx.groups.push(e.group);
    }
    if (e.kind === "progress") {
      statusText.textContent = "已处理 " + e.summary.valid + " 个来源";
    } else ctx.view?.summary(e.summary);
    if (e.kind === "terminal") {
      running = null;
      buttonState(false);
      const msg = {
        complete: demo ? "" : "搜索完成",
        cancelled: "搜索已取消",
        partial: "部分完成",
        failed: "搜索失败",
      }[e.summary.status];
      statusText.textContent = [
        msg,
        e.summary.errors[0],
        e.summary.notices?.[0],
      ]
        .filter(Boolean)
        .join(" · ");
      statusText.title = e.summary.errors.join("\n");
    }
  };
  try {
    const paths = demo ? [] : (picked ?? parsePaths(scopeInput.value));
    if (!demo && !paths.length) throw Error("请输入搜索路径");
    if (!names.length) throw Error("请至少勾选一个关键词");
    running = ctx;
    buttonState(true);
    statusText.textContent = demo ? "载入示例…" : "正在搜索…";
    ctx.id = await startSearch(
      { paths, terms: names, settings: { ...settings } },
      demo,
      handle,
    );
    if (ctx.cancel) await invoke("cancel_search", { jobId: ctx.id });
  } catch (err) {
    if (ctx.generation === generation) {
      running = null;
      buttonState(false);
      statusText.textContent = String(err);
    }
  }
}
runButton.onclick = () => runSearch();
window.addEventListener("result-style", () => {
  if (results) results.list.remeasure();
  if (sourceView) sourceView.list.remeasure();
});
let previousWidth = 0;
new ResizeObserver(() => {
  if (previousWidth !== scrollArea.clientWidth) {
    previousWidth = scrollArea.clientWidth;
    window.dispatchEvent(new Event("result-style"));
  }
}).observe(scrollArea);
(async () => {
  await bindSettings();
  bindScope();
  await showFirstRunGuide();
  await runSearch(true);
})().catch((err) => {
  statusText.textContent = String(err);
});
