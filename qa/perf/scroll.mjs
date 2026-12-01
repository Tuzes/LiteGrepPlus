// Executed by the WebDriver inside the release WebView.
window.frameSample = null;
const start = performance.now(), samples = [];
let prev = start, maxDom = 0, maxPages = 0;
function measureScroll(now) {
  if(now<=prev){requestAnimationFrame(measureScroll);return}
  samples.push(now-prev);prev=now;
  const index=Math.floor((now-start)/2500)%2;
  scrollArea.scrollTop+= (index ? -1 : 1)*1200*samples.at(-1)/1000;
  maxDom=Math.max(maxDom,document.querySelectorAll('.virtual-entry').length);
  maxPages=Math.max(maxPages,results.cache.pages.size);
  if(now-start<10000)requestAnimationFrame(measureScroll);
  else window.frameSample={samples,maxDom,maxPages};
}
requestAnimationFrame(measureScroll);
