// Keep each step anchored to the control that performs the described action.
const guideSteps = [
  ["#path-drop", "选择搜索范围", "输入路径、点击文件夹图标选择文件或目录，或把文件拖到左栏。应用会记住这个输入框的内容，下次打开时自动恢复。"],
  [".add-actions", "添加关键词和分组", "用「新增关键词」输入搜索词。「新增分组」可整理关键词。添加时可以选择所属分组，也可以稍后拖动关键词。"],
  [".keywords-head", "选择和管理关键词", "勾选要搜索的关键词，或勾选分组以选择组内的词。每行右侧的铅笔按钮可以改名，垃圾桶按钮可以删除。删除分组会一并删除其中的项目。"],
  [".search-options .option", "按正则表达式查找", "默认按普通文本匹配。勾选这里后，选中的关键词会作为正则表达式，例如用 [0-9]+ 查找连续数字。"],
  ["#run-search", "开始或取消搜索", "选好范围和关键词后，点击「搜索」。搜索过程中点击「取消搜索」即可停止。"],
  ["#results-panel .results-tools:not([hidden])", "查看和复制匹配结果", "结果按路径排序，悬停文件标题可查看完整路径。拖选文本后按 Ctrl+C（Mac 用 ⌘C）复制，双击可查看上下文。坏字节用 � 标记，其余文字照常搜索。搜索异常显示在列表末尾。"],
  ["#open-settings", "调整设置和管理插件", "从这里调整显示、缓存和工作线程，或导入导出关键词与设置。「插件管理」可以启停和添加读取器。以后可在「使用帮助」里重看指引。"],
  ["#workspace-splitter", "调整左右栏宽度", "拖动左右栏之间的分割线可调整宽度。也可用 Tab 聚焦分割线，再按左右方向键。"],
];

const guideDialog = byId("guide-dialog");
let guideWrites = Promise.resolve();
let guideIndex = 0;
let guideTarget;
let guideReplay = false;

function storeGuide(step) {
  guideWrites = guideWrites.then(() => invoke("save_guide_progress", {step}))
    .catch(err => { byId("status").textContent = "指引进度保存失败：" + err; });
}
function placeGuide() {
  if (!guideDialog.open || !guideTarget) return;
  const w = guideDialog.clientWidth, h = guideDialog.clientHeight;
  let rect = guideTarget.getBoundingClientRect();
  if (guideTarget === splitter && (!rect.width || !rect.height)) {
    renderGuide(guideIndex, false);
    return;
  }
  if (rect.bottom <= 0 || rect.top >= h) {
    const offset = rect.top - Math.max(0, (h - rect.height) / 2);
    window.scrollBy(0, offset);
    rect = guideTarget.getBoundingClientRect();
  }
  const clip = (v, max) => Math.max(0, Math.min(v, max));
  const x = clip(rect.left - 4, w), y = clip(rect.top - 4, h);
  const right = clip(rect.right + 4, w), bottom = clip(rect.bottom + 4, h);
  Object.assign(byId("guide-ring").style, {
    left: x + "px", top: y + "px", width: (right-x) + "px", height: (bottom-y) + "px",
  });
  const card = byId("guide-card");
  const cw = card.offsetWidth, ch = card.offsetHeight, gap = 12;
  let left = x, top = bottom + gap;
  if (top + ch > h - gap) {
    if (y - ch - gap >= gap) top = y - ch - gap;
    else {
      left = right + cw + gap * 2 <= w ? right + gap : x - cw - gap;
      top = y;
    }
  }
  card.style.left = (gap + clip(left-gap, w-cw-gap*2)) + "px";
  card.style.top = (gap + clip(top-gap, h-ch-gap*2)) + "px";
}
const guideObserver = new ResizeObserver(placeGuide);
function renderGuide(index, saveProgress = true) {
  guideObserver.disconnect();
  guideIndex = index;
  const [selector, title, help] = guideSteps[index];
  let description = help;
  guideTarget = document.querySelector(selector);
  if (guideTarget === splitter && (!splitter.offsetWidth || !splitter.offsetHeight)) {
    guideTarget = document.querySelector("#results-panel .results-tools:not([hidden]) .section-title");
    description = "窄窗口中，搜索配置和匹配结果上下排列。拉宽窗口后可拖动左右栏之间的分割线。";
  }
  byId("guide-count").textContent = "使用指引 · " + (index+1) + " / " + guideSteps.length;
  byId("guide-title").textContent = title;
  byId("guide-description").textContent = description;
  byId("guide-back").disabled = index === 0;
  byId("guide-next").textContent = index === guideSteps.length-1 ? "完成" : "下一步";
  if (!guideReplay && saveProgress) storeGuide(index);
  guideTarget.scrollIntoView({block:"nearest", inline:"nearest"});
  guideObserver.observe(guideTarget);
  guideObserver.observe(byId("guide-card"));
  placeGuide();
}
function startGuide(index, replay) {
  guideReplay = replay;
  guideDialog.showModal();
  renderGuide(index);
}
function finishGuide() {
  storeGuide(-1);
  guideObserver.disconnect();
  guideTarget = null;
  guideDialog.close();
  if (guideReplay) {
    settingsDialog.showModal();
    byId("replay-guide").focus();
  } else {
    byId("search-path").focus({preventScroll:true});
  }
}
async function showFirstRunGuide() {
  let index = 0;
  try { index = await invoke("load_guide_progress"); }
  catch (err) { byId("status").textContent = "指引进度读取失败：" + err; }
  if (index === -1) return;
  startGuide(Number.isInteger(index) && index >= 0 && index < guideSteps.length ? index : 0, false);
}
byId("guide-next").onclick = () => guideIndex+1 < guideSteps.length ? renderGuide(guideIndex+1) : finishGuide();
byId("guide-back").onclick = () => renderGuide(guideIndex-1);
byId("guide-skip").onclick = finishGuide;
guideDialog.oncancel = (event) => { event.preventDefault(); finishGuide(); };
byId("replay-guide").onclick = () => { settingsDialog.close(); startGuide(0, true); };
narrowLayout.addEventListener("change", () => {
  if (guideDialog.open) renderGuide(guideIndex, false);
});
window.addEventListener("resize", placeGuide);
window.addEventListener("scroll", placeGuide, true);
