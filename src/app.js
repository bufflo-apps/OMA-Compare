"use strict";
/* ===== Common progress status window (2026-12-23, all Bufflo/OMA apps) =====
   Fixed cute panel: job name, current item, % + bar, done/total count,
   elapsed time. Completion stays with a Close button (auto-hides after 8s);
   errors stay until closed. Unknown total = animated indeterminate bar,
   never a fake %. Background jobs (folder-size calc, auto index refresh)
   never overwrite a foreground job or a completion/error notice. */
const OMAProgress = (() => {
  let box = null, cur = null, bg = null, tick = null, autoHide = null;
  const ko = () => (document.documentElement.lang || "").startsWith("ko");
  const L = () => ko()
    ? { done: "완료 ✔", error: "오류", close: "닫기", elapsed: "경과", working: "작업 중…" }
    : { done: "Done ✔", error: "Error", close: "Close", elapsed: "elapsed", working: "Working…" };
  function ensure() {
    if (box) return box;
    box = document.createElement("div");
    box.className = "oma-prog"; box.hidden = true;
    box.setAttribute("role", "status"); box.setAttribute("aria-live", "polite");
    box.innerHTML = '<div class="oma-prog-head"><span class="oma-prog-title"></span>' +
      '<button type="button" class="oma-prog-close"></button></div>' +
      '<div class="oma-prog-current"></div>' +
      '<div class="oma-prog-bar"><div class="oma-prog-fill"></div></div>' +
      '<div class="oma-prog-meta"></div>';
    box.querySelector(".oma-prog-close").onclick = () => dismiss();
    document.body.appendChild(box);
    return box;
  }
  const fmtElapsed = (ms) => {
    const s = Math.max(0, Math.round(ms / 1000));
    return s < 60 ? s + "s" : Math.floor(s / 60) + ":" + String(s % 60).padStart(2, "0");
  };
  function render() {
    if (!cur) { if (box) box.hidden = true; return; }
    ensure(); box.hidden = false;
    box.className = "oma-prog" + (cur.mode === "done" ? " is-done" : cur.mode === "error" ? " is-error" : "");
    box.querySelector(".oma-prog-title").textContent =
      (cur.mode === "done" ? L().done + " · " : cur.mode === "error" ? L().error + " · " : "") + cur.title;
    box.querySelector(".oma-prog-current").textContent = cur.current || "";
    const fill = box.querySelector(".oma-prog-fill");
    const pct = cur.mode === "done" ? 100
      : (cur.total > 0 && cur.done != null) ? Math.min(100, Math.round(cur.done * 100 / cur.total)) : null;
    fill.className = "oma-prog-fill" + (pct == null && cur.mode === "run" ? " indeterminate" : "");
    fill.style.width = pct == null ? "" : pct + "%";
    const parts = [];
    if (cur.total > 0) parts.push((cur.done || 0) + " / " + cur.total);
    else if (cur.done != null && cur.done > 0) parts.push(String(cur.done));
    if (pct != null && cur.mode === "run") parts.push(pct + "%");
    if (cur.mode === "run") parts.push(L().working);
    parts.push(L().elapsed + " " + fmtElapsed((cur.finishedAt || Date.now()) - cur.startedAt));
    box.querySelector(".oma-prog-meta").textContent = parts.join(" · ");
    const btn = box.querySelector(".oma-prog-close");
    btn.textContent = "✕ " + L().close;
    btn.hidden = cur.mode === "run";
  }
  function armTick() {
    if (tick) return;
    tick = setInterval(() => { if (cur && cur.mode === "run") render(); }, 500);
  }
  function dismiss() {
    cur = null; clearTimeout(autoHide);
    if (bg && bg.mode === "run") { cur = bg; bg = null; }
    render();
  }
  function finish(job, mode, msg) {
    job.mode = mode; job.finishedAt = Date.now();
    if (msg) job.current = String(msg);
    if (mode === "done" && job.total > 0) job.done = job.total;
    if (bg === job) bg = null;
    if (cur === job) {
      render(); clearTimeout(autoHide);
      if (mode === "done") autoHide = setTimeout(dismiss, 8000);
    } else if (!cur) { cur = job; finish(job, mode, msg); }
    // else: a foreground notice is showing; this background result is
    // dropped rather than overwriting it (status bar still has the text).
  }
  function start(title, opts = {}) {
    const job = { title: String(title || ""), current: opts.current || "",
      done: opts.done != null ? opts.done : (opts.total > 0 ? 0 : null),
      total: opts.total || 0, mode: "run", startedAt: Date.now(), finishedAt: 0,
      background: !!opts.background };
    if (job.background && cur) { bg = job; }
    else { cur = job; clearTimeout(autoHide); render(); }
    armTick();
    return {
      update(done, total, current) {
        if (done != null) job.done = done;
        if (total != null) job.total = total;
        if (current != null) job.current = String(current);
        if (cur === job) render();
      },
      setTitle(t2) { job.title = String(t2); if (cur === job) render(); },
      done(msg) { finish(job, "done", msg); },
      error(msg) { finish(job, "error", msg); },
      hide() { if (bg === job) bg = null; if (cur === job) dismiss(); },
    };
  }
  async function wrap(title, fn, opts = {}) {
    const h = start(title, opts);
    try {
      const r = await fn(h);
      h.done(typeof opts.doneMsg === "function" ? opts.doneMsg(r) : opts.doneMsg);
      return r;
    } catch (e) { h.error(String(e)); throw e; }
  }
  return { start, wrap,
    update(d, t2, c) { if (cur && cur.mode === "run") { if (d != null) cur.done = d; if (t2 != null) cur.total = t2; if (c != null) cur.current = String(c); render(); } },
    done(msg) { if (cur) finish(cur, "done", msg); else { const h = start(msg || L().done); h.done(msg); } },
    error(msg) { if (cur) finish(cur, "error", msg); else { const h = start(L().error); h.error(msg); } },
    hide() { dismiss(); },
    isRunning() { return !!(cur && cur.mode === "run"); } };
})();
const $ = (id) => document.getElementById(id);
const invoke = window.__TAURI__?.core?.invoke;
const listen = window.__TAURI__?.event?.listen;
const DEMO = !invoke;

const THEMES = ["caramel","black","dark-green","navy","dark-gray","light-gray","slate","beige-pink","lavender","clean-white"];
const I18N = {
  en: {folderCompare:"Folder Compare",textCompare:"Text Compare",left:"Left",right:"Right",browse:"Browse…",
    criterion:"Compare by",critSizeDate:"Size + date",critSize:"Size only",critHash:"Content hash",
    excludes:"Exclude",compare:"Compare",same:"Same",different:"Different",leftOnly:"Left only",rightOnly:"Right only",
    syncLR:"Copy Left → Right",syncRL:"Copy Right → Left",cancel:"Cancel",run:"Run",close:"Close",
    folderHint:"Pick two folders and press Compare. Double-click a file to see the text diff.",
    textHint:"Pick two text files and press Compare.",
    name:"Name",status:"Status",leftSize:"Left size",rightSize:"Right size",leftDate:"Left date",rightDate:"Right date",
    comparing:"Comparing…",done:"Done",files:"files",dirs:"folders",
    confirmTitle:"Copy files?",confirmBody:(n,b,dir)=>`${n} file(s), ${b} will be copied ${dir}. Existing files with the same name are overwritten. Nothing is deleted.`,
    dirLR:"from Left to Right",dirRL:"from Right to Left",
    syncing:"Copying…",syncDone:(n,b)=>`Copied ${n} file(s), ${b}.`,syncErrors:(n)=>`${n} error(s)`,
    nothingToCopy:"Nothing to copy — already the same in that direction.",
    changed:"Changed",added:"Right only",removed:"Left only",
    pickFolder:"Pick a folder",pickFile:"Pick a file",needPaths:"Enter both paths first.",
    planning:"Planning copy…",error:"Error",elapsed:"elapsed"},
  ko: {folderCompare:"폴더 비교",textCompare:"텍스트 비교",left:"왼쪽",right:"오른쪽",browse:"찾기…",
    criterion:"비교 기준",critSizeDate:"크기 + 날짜",critSize:"크기만",critHash:"내용 해시",
    excludes:"제외",compare:"비교",same:"같음",different:"다름",leftOnly:"왼쪽만",rightOnly:"오른쪽만",
    syncLR:"왼쪽 → 오른쪽 복사",syncRL:"오른쪽 → 왼쪽 복사",cancel:"취소",run:"실행",close:"닫기",
    folderHint:"폴더 두 개를 고르고 비교를 누르세요. 파일을 더블클릭하면 텍스트 차이를 봐요.",
    textHint:"텍스트 파일 두 개를 고르고 비교를 누르세요.",
    name:"이름",status:"상태",leftSize:"왼쪽 크기",rightSize:"오른쪽 크기",leftDate:"왼쪽 날짜",rightDate:"오른쪽 날짜",
    comparing:"비교 중…",done:"완료",files:"파일",dirs:"폴더",
    confirmTitle:"파일을 복사할까요?",confirmBody:(n,b,dir)=>`${dir} ${n}개 파일, ${b}를 복사해요. 같은 이름 파일은 덮어써요. 삭제는 하지 않아요.`,
    dirLR:"왼쪽에서 오른쪽으로",dirRL:"오른쪽에서 왼쪽으로",
    syncing:"복사 중…",syncDone:(n,b)=>`${n}개 파일, ${b} 복사 완료.`,syncErrors:(n)=>`오류 ${n}건`,
    nothingToCopy:"복사할 게 없어요 — 그 방향으로는 이미 같아요.",
    changed:"바뀜",added:"오른쪽만",removed:"왼쪽만",
    pickFolder:"폴더 고르기",pickFile:"파일 고르기",needPaths:"양쪽 경로를 먼저 입력하세요.",
    planning:"복사 계획 세우는 중…",error:"오류",elapsed:"경과"}
};
let lang = "en";
const t = (k) => I18N[lang][k] ?? I18N.en[k] ?? k;

let settings = {language:"en",theme:"caramel",criterion:"size_date",
  excludes:"node_modules, target, .git",left_folder:"",right_folder:"",left_file:"",right_file:""};
let lastCompare = null;

function fmtSize(n){
  if(n==null) return "—";
  if(n<1024) return n+" B";
  const u=["KB","MB","GB","TB"]; let v=n;
  for(const s of u){ v/=1024; if(v<1024) return v.toFixed(v>=100?0:1)+" "+s; }
  return v.toFixed(1)+" PB";
}
function fmtDate(sec){
  if(!sec) return "—";
  const d=new Date(sec*1000);
  const p=(x)=>String(x).padStart(2,"0");
  return `${d.getFullYear()}-${p(d.getMonth()+1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}`;
}
function esc(s){return String(s).replace(/[&<>"']/g,c=>({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"}[c]));}
function setStatus(msg,isErr){ const el=$("status"); el.textContent=msg; el.className=isErr?"error":""; }

function applyI18n(){
  document.documentElement.lang = lang;
  document.querySelectorAll("[data-i18n]").forEach(el=>{ el.textContent = t(el.dataset.i18n); });
  if(lastCompare) renderCompare(lastCompare);
}
function applyTheme(name){
  document.documentElement.dataset.theme = name;
  $("themeSel").value = name;
}
async function saveSettings(){
  settings.language = lang;
  settings.theme = $("themeSel").value;
  settings.criterion = $("criterionSel").value;
  settings.excludes = $("excludes").value;
  settings.left_folder = $("leftFolder").value;
  settings.right_folder = $("rightFolder").value;
  settings.left_file = $("leftFile").value;
  settings.right_file = $("rightFile").value;
  if(invoke){ try{ await invoke("save_settings",{settings}); }catch(e){} }
  else localStorage.setItem("omacompare-settings",JSON.stringify(settings));
}

// ---- demo data (browser screenshot only) ----
function demoCompare(){
  const now = Math.floor(Date.now()/1000);
  const e=(rel,is_dir,status,ls,rs,lm,rm)=>({rel,is_dir,status,left_size:ls,right_size:rs,left_mtime:lm,right_mtime:rm});
  const entries=[
    e("src",true,"same",null,null,now-86400,now-86400),
    e("src/main.rs",false,"different",12480,13102,now-3600,now-7200),
    e("src/lib.rs",false,"same",8021,8021,now-86400,now-86400),
    e("src/util.rs",false,"left_only",3110,null,now-1800,null),
    e("README.md",false,"different",2048,1980,now-600,now-90000),
    e("Cargo.toml",false,"same",412,412,now-86400,now-86400),
    e("assets",true,"same",null,null,now-86400,now-86400),
    e("assets/logo.png",false,"same",48210,48210,now-86400,now-86400),
    e("assets/new-banner.png",false,"right_only",null,91544,null,now-300),
    e("notes.txt",false,"left_only",640,null,now-120,null),
  ];
  const summary={same:5,different:2,left_only:2,right_only:1,files:8,dirs:2};
  return {entries,summary};
}
function demoDiff(){
  const l=(kind,ln,rn,lt,rt)=>({kind,left_no:ln,right_no:rn,left_text:lt,right_text:rt});
  const lines=[
    l("same",1,1,"fn main() {","fn main() {"),
    l("changed",2,2,'    println!("hello");','    println!("hello, world");'),
    l("same",3,3,"    let total = sum(&items);","    let total = sum(&items);"),
    l("left",4,null,"    debug_log(total);",""),
    l("right",null,4,"","    save_report(total);"),
    l("same",5,5,"}","}"),
  ];
  return {lines,same:3,changed:1,left_only:1,right_only:1};
}

// ---- folder compare ----
function statusLabel(s){ return {same:t("same"),different:t("different"),left_only:t("leftOnly"),right_only:t("rightOnly")}[s]; }
function renderCompare(result){
  lastCompare = result;
  const s = result.summary;
  $("summary").innerHTML =
    `<span class="chip same">${t("same")} ${s.same}</span>`+
    `<span class="chip different">${t("different")} ${s.different}</span>`+
    `<span class="chip left_only">${t("leftOnly")} ${s.left_only}</span>`+
    `<span class="chip right_only">${t("rightOnly")} ${s.right_only}</span>`+
    `<span class="chip">${s.files} ${t("files")} · ${s.dirs} ${t("dirs")}</span>`;
  const show = {same:$("fSame").checked,different:$("fDiff").checked,left_only:$("fLeft").checked,right_only:$("fRight").checked};
  const rows = result.entries.filter(e=>show[e.status]).map(e=>{
    const depth = e.rel.split("/").length-1;
    const base = e.rel.split("/").pop();
    const icon = e.is_dir ? '<span class="dir-icon">📁</span> ' : "📄 ";
    return `<tr class="entry st-${e.status}" data-rel="${esc(e.rel)}" data-dir="${e.is_dir?1:0}">
      <td class="name" style="padding-left:${10+depth*20}px" title="${esc(e.rel)}">${icon}${esc(base)}</td>
      <td><span class="badge ${e.status}">${statusLabel(e.status)}</span></td>
      <td class="num">${fmtSize(e.left_size)}</td><td class="num">${fmtSize(e.right_size)}</td>
      <td class="num">${fmtDate(e.left_mtime)}</td><td class="num">${fmtDate(e.right_mtime)}</td></tr>`;
  }).join("");
  $("folderResult").innerHTML =
    `<table><thead><tr><th>${t("name")}</th><th>${t("status")}</th><th>${t("leftSize")}</th><th>${t("rightSize")}</th><th>${t("leftDate")}</th><th>${t("rightDate")}</th></tr></thead><tbody>${rows}</tbody></table>`;
  document.querySelectorAll("tr.entry").forEach(tr=>{
    tr.addEventListener("dblclick",()=>{
      if(tr.dataset.dir==="1") return;
      const rel = tr.dataset.rel;
      $("leftFile").value = $("leftFolder").value.replace(/\/$/,"")+"/"+rel;
      $("rightFile").value = $("rightFolder").value.replace(/\/$/,"")+"/"+rel;
      switchTab("text");
      runDiff();
    });
  });
}
async function runCompare(){
  const left=$("leftFolder").value.trim(), right=$("rightFolder").value.trim();
  if(!DEMO && (!left||!right)){ setStatus(t("needPaths"),true); return; }
  setStatus(t("comparing"));
  $("compareBtn").disabled = true;
  const prog = OMAProgress.start(t("comparing"), { current: left + " ↔ " + right });
  try{
    const result = DEMO ? demoCompare()
      : await invoke("compare",{left,right,criterion:$("criterionSel").value,excludes:$("excludes").value});
    renderCompare(result);
    setStatus(t("done"));
    prog.done(`${result.summary.files} ${t("files")} · ${result.summary.dirs} ${t("dirs")}`);
    saveSettings();
  }catch(e){ setStatus(String(e),true); prog.error(String(e)); }
  $("compareBtn").disabled = false;
}

// ---- text diff ----
function renderDiff(diff){
  $("diffSummary").innerHTML =
    `<span class="chip same">${t("same")} ${diff.same}</span>`+
    `<span class="chip different">${t("changed")} ${diff.changed}</span>`+
    `<span class="chip left_only">${t("removed")} ${diff.left_only}</span>`+
    `<span class="chip right_only">${t("added")} ${diff.right_only}</span>`;
  const rows = diff.lines.map(l=>
    `<tr class="d-${l.kind}"><td class="lineno">${l.left_no??""}</td><td class="side side-l">${esc(l.left_text)||" "}</td>`+
    `<td class="lineno">${l.right_no??""}</td><td class="side side-r">${esc(l.right_text)||" "}</td></tr>`).join("");
  $("diffResult").innerHTML = `<table class="diff-table"><tbody>${rows}</tbody></table>`;
}
async function runDiff(){
  const left=$("leftFile").value.trim(), right=$("rightFile").value.trim();
  if(!DEMO && (!left||!right)){ setStatus(t("needPaths"),true); return; }
  setStatus(t("comparing"));
  const prog = OMAProgress.start(t("comparing"), { current: left + " ↔ " + right });
  try{
    const diff = DEMO ? demoDiff() : await invoke("diff_text",{left,right});
    renderDiff(diff);
    setStatus(t("done"));
    prog.done(`${t("same")} ${diff.same} · ${t("changed")} ${diff.changed}`);
    saveSettings();
  }catch(e){ setStatus(String(e),true); prog.error(String(e)); }
}

// ---- sync with confirm + progress popup ----
let modalResolve = null;
function showModal(title, bodyHtml, okLabel){
  $("modalTitle").textContent = title;
  $("modalBody").innerHTML = bodyHtml;
  $("modalProgress").classList.add("hidden");
  $("modalOk").textContent = okLabel;
  $("modalOk").classList.remove("hidden");
  $("modalCancel").textContent = t("cancel");
  $("modalCancel").classList.remove("hidden");
  $("modalBack").classList.remove("hidden");
  return new Promise(res=>{ modalResolve = res; });
}
function closeModal(val){
  $("modalBack").classList.add("hidden");
  if(modalResolve){ modalResolve(val); modalResolve=null; }
}
$("modalOk").addEventListener("click",()=>closeModal(true));
$("modalCancel").addEventListener("click",()=>closeModal(false));

async function runSync(direction){
  const left=$("leftFolder").value.trim(), right=$("rightFolder").value.trim();
  if(!DEMO && (!left||!right)){ setStatus(t("needPaths"),true); return; }
  const args = {left,right,direction,criterion:$("criterionSel").value,excludes:$("excludes").value};
  let plan;
  const planProg = OMAProgress.start(t("planning"), { current: left + " ↔ " + right });
  try{
    plan = DEMO ? {copy: direction==="left_to_right"?["src/main.rs","src/util.rs","README.md","notes.txt"]:["src/main.rs","README.md","assets/new-banner.png"], bytes: 20480}
      : await invoke("plan_sync",args);
  }catch(e){ setStatus(String(e),true); planProg.error(String(e)); return; }
  if(plan.copy.length===0){ setStatus(t("nothingToCopy")); planProg.done(t("nothingToCopy")); return; }
  planProg.hide();
  const dirText = direction==="left_to_right" ? t("dirLR") : t("dirRL");
  const list = plan.copy.slice(0,200).join("\n") + (plan.copy.length>200?`\n… +${plan.copy.length-200}`:"");
  const ok = await showModal(t("confirmTitle"),
    `<p>${esc(t("confirmBody")(plan.copy.length,fmtSize(plan.bytes),dirText))}</p><div class="filelist">${esc(list)}</div>`,
    t("run"));
  if(!ok) return;

  // progress popup
  $("modalTitle").textContent = t("syncing");
  $("modalBody").innerHTML = "";
  $("modalProgress").classList.remove("hidden");
  $("modalOk").classList.add("hidden");
  $("modalCancel").classList.add("hidden");
  $("modalBack").classList.remove("hidden");
  const syncStartedAt = Date.now();
  const elapsed=()=>{ const s=Math.max(0,Math.round((Date.now()-syncStartedAt)/1000));
    return t("elapsed")+" "+(s<60?s+"s":Math.floor(s/60)+":"+String(s%60).padStart(2,"0")); };
  const setProgress=(done,total,current)=>{
    const pct = total? Math.round(done/total*100):100;
    $("barFill").style.width = pct+"%";
    $("progressText").textContent = `${done} / ${total} (${pct}%) ${current||""} · ${elapsed()}`;
  };
  const syncTimer=setInterval(()=>{ if(!$("modalProgress").classList.contains("hidden"))
    $("progressText").textContent=$("progressText").textContent.replace(/ · [^·]*$/, " · "+elapsed()); },500);
  setProgress(0,plan.copy.length,"");
  let unlisten = null;
  if(listen){ unlisten = await listen("sync-progress",ev=>setProgress(ev.payload.done,ev.payload.total,ev.payload.current)); }
  try{
    let report;
    if(DEMO){
      for(let i=0;i<=plan.copy.length;i++){ setProgress(i,plan.copy.length,plan.copy[i]||""); await new Promise(r=>setTimeout(r,180)); }
      report = {copied:plan.copy.length,bytes:plan.bytes,errors:[]};
    }else{
      report = await invoke("run_sync",args);
    }
    if(unlisten) unlisten();
    clearInterval(syncTimer);
    setProgress(plan.copy.length,plan.copy.length,"");
    $("modalTitle").textContent = report.errors.length ? t("error") : t("done")+" ✔";
    let body = `<p>${esc(t("syncDone")(report.copied,fmtSize(report.bytes)))}</p>`;
    if(report.errors.length) body += `<p class="error">${esc(t("syncErrors")(report.errors.length))}</p><div class="filelist">${esc(report.errors.join("\n"))}</div>`;
    $("modalBody").innerHTML = body;
    $("modalOk").textContent = t("close");
    $("modalOk").classList.remove("hidden");
    setStatus(t("syncDone")(report.copied,fmtSize(report.bytes)), report.errors.length>0);
    await new Promise(res=>{ modalResolve=res; });
    closeModal(true);
    runCompare();
  }catch(e){
    if(unlisten) unlisten();
    clearInterval(syncTimer);
    $("modalTitle").textContent = t("error");
    $("modalBody").innerHTML = `<p class="error">${esc(String(e))}</p>`;
    $("modalOk").textContent = t("close");
    $("modalOk").classList.remove("hidden");
    setStatus(String(e),true);
    await new Promise(res=>{ modalResolve=res; });
    closeModal(false);
  }
}

// ---- pickers ----
async function pickInto(inputId, directory){
  if(DEMO){ setStatus(t("needPaths")); return; }
  try{
    const picked = await invoke("pick_path",{directory,start:$(inputId).value});
    if(picked){ $(inputId).value = picked; saveSettings(); }
  }catch(e){ setStatus(String(e),true); }
}

// ---- tabs ----
function switchTab(which){
  $("tabFolder").classList.toggle("active",which==="folder");
  $("tabText").classList.toggle("active",which==="text");
  $("folderPane").classList.toggle("hidden",which!=="folder");
  $("textPane").classList.toggle("hidden",which!=="text");
}
$("tabFolder").addEventListener("click",()=>switchTab("folder"));
$("tabText").addEventListener("click",()=>switchTab("text"));

// ---- init ----
(async function init(){
  const themeSel = $("themeSel");
  THEMES.forEach(name=>{
    const o=document.createElement("option"); o.value=name; o.textContent=name; themeSel.appendChild(o);
  });
  if(DEMO){
    $("demoBadge").classList.remove("hidden");
    try{ const s=JSON.parse(localStorage.getItem("omacompare-settings")||"null"); if(s) settings={...settings,...s}; }catch(e){}
    $("leftFolder").value="/home/user/project-a";
    $("rightFolder").value="/home/user/project-b";
    $("leftFile").value="/home/user/project-a/src/main.rs";
    $("rightFile").value="/home/user/project-b/src/main.rs";
  }else{
    try{ settings = await invoke("get_settings"); }catch(e){}
    $("leftFolder").value = settings.left_folder||"";
    $("rightFolder").value = settings.right_folder||"";
    $("leftFile").value = settings.left_file||"";
    $("rightFile").value = settings.right_file||"";
  }
  lang = settings.language==="ko" ? "ko" : "en";
  $("langSel").value = lang;
  $("criterionSel").value = settings.criterion||"size_date";
  if(settings.excludes!=null) $("excludes").value = settings.excludes;
  applyTheme(THEMES.includes(settings.theme)?settings.theme:"caramel");
  applyI18n();

  themeSel.addEventListener("change",()=>{ applyTheme(themeSel.value); saveSettings(); });
  $("langSel").addEventListener("change",()=>{ lang=$("langSel").value; applyI18n(); saveSettings(); });
  $("compareBtn").addEventListener("click",runCompare);
  $("diffBtn").addEventListener("click",runDiff);
  $("syncLR").addEventListener("click",()=>runSync("left_to_right"));
  $("syncRL").addEventListener("click",()=>runSync("right_to_left"));
  $("swapFolders").addEventListener("click",()=>{
    const a=$("leftFolder").value; $("leftFolder").value=$("rightFolder").value; $("rightFolder").value=a;
  });
  $("pickLeftFolder").addEventListener("click",()=>pickInto("leftFolder",true));
  $("pickRightFolder").addEventListener("click",()=>pickInto("rightFolder",true));
  $("pickLeftFile").addEventListener("click",()=>pickInto("leftFile",false));
  $("pickRightFile").addEventListener("click",()=>pickInto("rightFile",false));
  ["fSame","fDiff","fLeft","fRight"].forEach(id=>$(id).addEventListener("change",()=>{ if(lastCompare) renderCompare(lastCompare); }));
  ["leftFolder","rightFolder","leftFile","rightFile","excludes","criterionSel"].forEach(id=>$(id).addEventListener("change",saveSettings));
  document.addEventListener("keydown",e=>{
    if(e.key==="Enter" && (e.target.id==="leftFolder"||e.target.id==="rightFolder")) runCompare();
    if(e.key==="Enter" && (e.target.id==="leftFile"||e.target.id==="rightFile")) runDiff();
  });

  if(DEMO){ runCompare(); }
})();
