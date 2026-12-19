// More text on screen than the 2048 × 2048 text atlas holds at four pixels a
// unit (a long store page on a tablet, Lataa pelejä 2026-12-19). First only
// the top rows show; then all of them, scrolled by one unit a frame: the
// atlas fills in the middle of a frame. Every line must read right. Before
// the fix the atlas was started again mid-frame and the top rows, placed
// earlier, showed the letters of rows written over them.
const WORDS = ["kettu", "pöllö", "karhu", "hirvi", "jänis", "orava", "ilves", "majava", "saukko", "näätä"];
const rows: string[] = [];
for (let i = 0; i < 40; i++) {
  rows.push("Rivi " + i + ": " + WORDS[i % 10] + " ja " + WORDS[Math.floor(i / 10)] + " pihalla");
}
let t = 0;
function tick(dt: number) { t += dt; }
function view() {
  const n = t < 0.2 ? 10 : rows.length;
  const y = t < 0.2 ? 0 : Math.round((t - 0.2) * 60) % 3;
  return <div class="s"><div class="list" style={{ marginTop: -y }}>{rows.slice(0, n).map((r) => <div class="row"><div class="txt">{r}</div></div>)}</div></div>;
}
