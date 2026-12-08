const splitter = byId("workspace-splitter");
const workspace = splitter.parentElement;
const sidebar = byId("search-sidebar");
const narrowLayout = matchMedia("(max-width: 670px)");
let resizeStart;

function sidebarRange() {
  const min = parseInt(getComputedStyle(workspace).getPropertyValue("--panel-min"), 10);
  return [min, workspace.clientWidth - min - splitter.offsetWidth];
}

function setSidebarWidth(width) {
  const [min, max] = sidebarRange();
  workspace.style.setProperty("--sidebar-width", Math.max(min, Math.min(max, width)) + "px");
}

splitter.addEventListener("pointerdown", (event) => {
  if (event.button !== 0 || resizeStart) return;
  resizeStart = { x: event.clientX, width: sidebar.offsetWidth };
  splitter.setPointerCapture(event.pointerId);
  splitter.classList.add("is-resizing");
});
splitter.addEventListener("pointermove", (event) => {
  if (splitter.hasPointerCapture(event.pointerId))
    setSidebarWidth(resizeStart.width + event.clientX - resizeStart.x);
});
splitter.addEventListener("lostpointercapture", () => {
  resizeStart = null;
  splitter.classList.remove("is-resizing");
});
splitter.addEventListener("keydown", (event) => {
  const [min, max] = sidebarRange();
  const width = {
    ArrowLeft: sidebar.offsetWidth - 20,
    ArrowRight: sidebar.offsetWidth + 20,
    Home: min,
    End: max,
  }[event.key];
  if (width === undefined) return;
  event.preventDefault();
  setSidebarWidth(width);
});

const splitterObserver = new ResizeObserver(() => {
  if (narrowLayout.matches) return;
  const [min, max] = sidebarRange();
  splitter.setAttribute("aria-valuemin", min);
  splitter.setAttribute("aria-valuemax", max);
  splitter.setAttribute("aria-valuenow", sidebar.offsetWidth);
  splitter.setAttribute("aria-valuetext", sidebar.offsetWidth + " 像素");
});
splitterObserver.observe(workspace);
splitterObserver.observe(sidebar);
