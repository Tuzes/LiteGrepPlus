// Keep each step anchored to the control that performs the described action.
const guideSteps = [
  ["#path-drop", "选择搜索范围", "在这里输入路径，或点击文件夹图标选择文件和目录。也可以把要搜索的文件拖到左栏。"],
  [".keywords-head", "勾选关键词", "在下方关键词树中勾选要查找的词。勾选分组可以一起选择组内的词，右侧会显示已选数量。"],
  [".add-actions", "添加关键词和分组", "用「新增关键词」输入自己的搜索词。需要管理多组条件时，可先新增分组，再把关键词拖入组内。"],
  [".search-options .option", "按正则表达式查找", "默认按普通文本匹配。勾选这里后，选中的关键词会作为正则表达式，例如用 [0-9]+ 查找连续数字。"],
  ["#run-demo", "开始或取消搜索", "选好范围和关键词后，点击「搜索」。搜索过程中再次点击这个按钮即可取消。"],
  ["#results-panel .results-tools:not([hidden])", "查看结果与命中位置", "结果按文件分组。双击命中行可查看上下文；Office 和 PDF 会显示段落、工作表行、幻灯片或页码。在预览右上角可用默认应用打开文件。"],
  ["#open-settings", "调整设置和管理插件", "从这里调整显示、缓存和工作线程，或导入导出关键词与设置。「插件管理」可以启停和添加读取器。以后可在「使用帮助」里重看指引。"],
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
  const rect = guideTarget.getBoundingClientRect();
  const w = guideDialog.clientWidth, h = guideDialog.clientHeight;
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
function renderGuide(index) {
  guideObserver.disconnect();
  guideIndex = index;
  const [selector, title, description] = guideSteps[index];
  guideTarget = document.querySelector(selector);
  byId("guide-count").textContent = "使用指引 · " + (index+1) + " / " + guideSteps.length;
  byId("guide-title").textContent = title;
  byId("guide-description").textContent = description;
  byId("guide-back").disabled = index === 0;
  byId("guide-next").textContent = index === guideSteps.length-1 ? "完成" : "下一步";
  if (!guideReplay) storeGuide(index);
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
window.addEventListener("resize", placeGuide);
window.addEventListener("scroll", placeGuide, true);
