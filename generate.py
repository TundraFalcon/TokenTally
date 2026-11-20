# -*- coding: utf-8 -*-
"""Codex + WorkBuddy 用量仪表盘：支持 今日/本周/本月/全部 切换，按模型统计 token、命中率、额度推算。"""
import json, os, glob, time, datetime
from collections import defaultdict

CODEX_ROOT = os.path.expanduser(r"~/.codex/sessions")
WB_ROOT = os.path.expanduser(r"~/.workbuddy/projects")
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "usage-by-model.html")

# (date, source, model) -> [req, uncached_in, cached_in, out]
data = defaultdict(lambda: [0, 0, 0, 0])


def add(date, source, model, inp, cached, out):
    if inp == 0 and cached == 0 and out == 0:
        return
    row = data[(date, source, model)]
    row[0] += 1
    row[1] += max(inp - cached, 0)
    row[2] += cached
    row[3] += out


def codex_scan():
    files = glob.glob(os.path.join(CODEX_ROOT, "**", "rollout-*.jsonl"), recursive=True)
    for p in files:
        turn_model, last_model = {}, None
        try:
            lines = open(p, encoding="utf-8", errors="replace").read().splitlines()
        except OSError:
            continue
        for line in lines:
            if "turn_context" not in line and "token_usage_record" not in line:
                continue
            try:
                o = json.loads(line)
            except Exception:
                continue
            t, pl = o.get("type"), o.get("payload") or {}
            if t == "turn_context":
                m = pl.get("model")
                if m:
                    turn_model[pl.get("turn_id")] = m
                    last_model = m
            elif t == "token_usage_record":
                u = pl.get("usage") or {}
                m = turn_model.get(pl.get("turn_id")) or last_model or "unknown"
                ts = o.get("timestamp") or ""
                if not ts:
                    continue
                try:
                    d = time.strftime("%Y-%m-%d", time.localtime(
                        datetime.datetime.fromisoformat(ts.replace("Z", "+00:00")).timestamp()))
                except Exception:
                    d = ts[:10]
                add(d, "Codex", m, int(u.get("input_tokens") or 0),
                    int(u.get("cached_input_tokens") or 0), int(u.get("output_tokens") or 0))
    return len(files)


def wb_scan():
    files = glob.glob(os.path.join(WB_ROOT, "**", "*.jsonl"), recursive=True)
    seen = set()
    for p in files:
        try:
            lines = open(p, encoding="utf-8", errors="replace").read().splitlines()
        except OSError:
            continue
        for line in lines:
            if '"usage"' not in line or '"model"' not in line:
                continue
            try:
                o = json.loads(line)
            except Exception:
                continue
            pd = o.get("providerData") or {}
            u, m = pd.get("usage"), pd.get("model")
            if not isinstance(u, dict) or not m:
                continue
            k = (o.get("id"), m, u.get("totalTokens"))
            if k in seen:
                continue
            seen.add(k)
            inp = int(u.get("inputTokens") or u.get("input_tokens") or 0)
            out = int(u.get("outputTokens") or u.get("output_tokens") or 0)
            cached = 0
            det = u.get("inputTokensDetails") or []
            if isinstance(det, list) and det and isinstance(det[0], dict):
                cached = int(det[0].get("cached_tokens") or 0)
            ts = o.get("timestamp") or 0
            if not ts:
                continue
            d = time.strftime("%Y-%m-%d", time.localtime(ts / 1000))
            add(d, "WorkBuddy", m, inp, cached, out)
    return len(files)


def main():
    ncx, nwb = codex_scan(), wb_scan()
    records = [[d, s, m] + v for (d, s, m), v in data.items()]
    payload = {"records": records, "generated": time.strftime("%Y-%m-%d %H:%M"),
               "codex_files": ncx, "wb_files": nwb}
    js_data = json.dumps(payload, ensure_ascii=False, separators=(",", ":"))

    html = """<!DOCTYPE html>
<html lang="zh-CN"><head><meta charset="utf-8">
<title>模型用量仪表盘</title>
<style>
:root{--bg:#14161c;--card:#1c1f27;--sub:#232732;--fg:#e6e9ef;--muted:#9aa3b2;--line:#2c313c;
--c1:#5b9cf5;--c2:#8b7bf0;--c3:#f0a35b;--ok:#34c77b}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--fg);font:14px/1.6 -apple-system,"Segoe UI","Microsoft YaHei",sans-serif;padding:26px}
h1{font-size:21px;margin:0 0 4px}
.sub{color:var(--muted);font-size:12.5px;margin-bottom:18px}
.tabs{display:flex;gap:8px;margin-bottom:18px;flex-wrap:wrap}
.tab{background:var(--sub);border:1px solid var(--line);color:#c8cfdb;padding:6px 16px;border-radius:999px;cursor:pointer;font-size:13px}
.tab.on{background:#2b4a7d;border-color:#3f6cad;color:#fff}
.cards{display:grid;grid-template-columns:repeat(auto-fit,minmax(160px,1fr));gap:12px;margin-bottom:18px}
.card{background:var(--card);border:1px solid var(--line);border-radius:12px;padding:13px 16px}
.card .k{color:var(--muted);font-size:12px}
.card .v{font-size:21px;font-weight:600;margin-top:2px;font-variant-numeric:tabular-nums}
.card .s{color:var(--muted);font-size:11px;margin-top:2px}
section{background:var(--card);border:1px solid var(--line);border-radius:12px;padding:16px 18px;margin-bottom:18px}
h2{font-size:14px;margin:0 0 14px;color:#cfd6e4;font-weight:600;display:flex;justify-content:space-between;align-items:center;gap:12px}
h2 .hint{color:var(--muted);font-size:11.5px;font-weight:400}
.row{display:grid;grid-template-columns:190px 1fr 150px;gap:10px;align-items:center;margin-bottom:9px}
.name{font-size:12.5px;color:#c8cfdb;text-align:right;overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.bar{display:flex;height:22px;border-radius:3px;overflow:hidden;background:#20242d}
.bar div{height:100%}
.bar div:hover{filter:brightness(1.25)}
.meta{font-size:11.5px;color:var(--muted);font-variant-numeric:tabular-nums;white-space:nowrap}
.legend{display:flex;gap:16px;color:var(--muted);font-size:11.5px;margin-top:10px;padding-left:200px}
.legend i{display:inline-block;width:9px;height:9px;border-radius:2px;margin-right:5px}
table{width:100%;border-collapse:collapse;font-size:12.5px}
th,td{padding:7px 9px;border-bottom:1px solid var(--line);text-align:left;white-space:nowrap}
th{color:var(--muted);font-weight:500;font-size:11.5px}
td.n{text-align:right;font-variant-numeric:tabular-nums}
.hit{display:inline-block;min-width:56px;padding:1px 7px;border-radius:999px;font-size:11px;background:#1f2b22;color:#7fe0a8;text-align:center}
.hit.low{background:#2b2320;color:#f0a35b}
.hit.mid{background:#26242b;color:#c0a7f5}
.empty{color:var(--muted);padding:10px 0}
.day{display:flex;gap:5px;align-items:flex-end;height:150px;overflow-x:auto}
.day .col{display:flex;flex-direction:column;justify-content:flex-end;gap:2px;height:100%;min-width:16px;flex:1}
.day .col b{display:block;border-radius:2px 2px 0 0}
.dayx{display:flex;gap:5px;margin-top:6px;color:#6b7484;font-size:9.5px;overflow-x:auto}
.dayx div{min-width:16px;flex:1;text-align:center}
.chips{display:flex;gap:8px;flex-wrap:wrap;margin-bottom:12px}
.chip{background:var(--sub);border:1px solid var(--line);border-radius:8px;padding:4px 10px;font-size:11.5px;color:#aab3c2;cursor:pointer}
.chip.on{background:#2b4a7d;border-color:#3f6cad;color:#fff}
.row[data-m]{cursor:pointer}
</style></head><body>
<h1>模型用量仪表盘</h1>
<div class="sub" id="sub"></div>
<div class="tabs" id="ranges"></div>
<div class="cards" id="cards"></div>

<section>
  <h2>按模型用量 <span class="hint">点击某行可只看该模型</span></h2>
  <div class="chips" id="srcFilter"></div>
  <div id="modelBars"></div>
  <div class="legend"><span><i style="background:var(--c1)"></i>输入(未缓存)</span><span><i style="background:var(--c2)"></i>缓存输入</span><span><i style="background:var(--c3)"></i>输出</span></div>
</section>

<section>
  <h2>缓存命中率 <span class="hint">缓存输入 ÷ (缓存输入 + 未缓存输入)</span></h2>
  <div id="hitBars"></div>
</section>

<section>
  <h2>模型明细</h2>
  <div id="modelTable"></div>
</section>

<section>
  <h2>每日用量 <span class="hint">按所选范围</span></h2>
  <div id="daily"></div>
</section>

<script>
const DATA = __DATA__;
const R = DATA.records;
const DAY = 86400000;
const today = new Date(); today.setHours(0,0,0,0);
const pad = n => String(n).padStart(2,'0');
const localD = d => d.getFullYear()+'-'+pad(d.getMonth()+1)+'-'+pad(d.getDate());
let range = 'week', srcFilter = 'all', modelFilter = null;

function rangeStart(r){
  const t = new Date(today);
  if (r==='day') return t;
  if (r==='week'){ const dow=(t.getDay()+6)%7; return new Date(t.getTime()-dow*DAY); }
  if (r==='month') return new Date(t.getFullYear(), t.getMonth(), 1);
  return null;
}
function fmt(n){ n=+n; if(n>=1e9) return (n/1e9).toFixed(2)+'B'; if(n>=1e6) return (n/1e6).toFixed(2)+'M'; if(n>=1e3) return (n/1e3).toFixed(1)+'K'; return Math.round(n).toString(); }
function pct(x){ return (x*100).toFixed(1)+'%'; }

function filtered(){
  const st = rangeStart(range);
  const stStr = st ? localD(st) : null;
  return R.filter(r => (!stStr || r[0] >= stStr) && (srcFilter==='all' || r[1]===srcFilter));
}
function agg(){
  const byModel = new Map(); let req=0,u=0,c=0,o=0;
  for (const r of filtered()){
    const [,src,m,rr,uu,cc,oo] = r;
    const a = byModel.get(m) || {model:m, req:0, u:0, c:0, o:0, sources:new Set()};
    a.req+=rr; a.u+=uu; a.c+=cc; a.o+=oo; a.sources.add(src);
    byModel.set(m, a);
    req+=rr; u+=uu; c+=cc; o+=oo;
  }
  return {models:[...byModel.values()].sort((x,y)=>(y.u+y.c+y.o)-(x.u+x.c+x.o)), req,u,c,o};
}
function daysCovered(){
  const st = rangeStart(range);
  const set = new Set(filtered().map(r=>r[0]));
  if (!st) { if(!set.size) return 1; const ds=[...set].sort(); return Math.max(1, Math.round((new Date(ds[ds.length-1])-new Date(ds[0]))/DAY)+1); }
  return Math.max(1, Math.round((today - st)/DAY)+1);
}

function render(){
  document.getElementById('sub').textContent =
    '数据来源：Codex '+DATA.codex_files+' 个会话 + WorkBuddy '+DATA.wb_files+' 个会话文件 · 生成于 '+DATA.generated;

  const ranges = [['day','今日'],['week','本周'],['month','本月'],['all','全部']];
  document.getElementById('ranges').innerHTML = ranges.map(function(x){
    return '<div class="tab '+(range===x[0]?'on':'')+'" data-r="'+x[0]+'">'+x[1]+'</div>';
  }).join('');

  const srcs = [['all','全部来源'],['Codex','Codex'],['WorkBuddy','WorkBuddy']];
  document.getElementById('srcFilter').innerHTML = srcs.map(function(x){
    return '<div class="chip '+(srcFilter===x[0]?'on':'')+'" data-s="'+x[0]+'">'+x[1]+'</div>';
  }).join('') + (modelFilter?'<div class="chip on" data-clear="1">模型：'+modelFilter+' ✕</div>':'');

  const A = agg();
  const total = A.u + A.c + A.o;
  const hit = (A.c + A.u) ? A.c/(A.c+A.u) : 0;
  const days = daysCovered();
  const perDay = total/days;
  document.getElementById('cards').innerHTML = [
    ['总用量', fmt(total), '未缓存 '+fmt(A.u)+' · 输出 '+fmt(A.o)],
    ['缓存输入', fmt(A.c), '命中率 '+pct(hit)],
    ['请求数', A.req.toLocaleString(), days+' 天内'],
    ['日均用量', fmt(perDay), '按所选范围折算'],
    ['月度推算', fmt(perDay*30), '以当前日均估算']
  ].map(function(x){
    return '<div class="card"><div class="k">'+x[0]+'</div><div class="v">'+x[1]+'</div><div class="s">'+x[2]+'</div></div>';
  }).join('');

  const rows = modelFilter ? A.models.filter(function(m){return m.model===modelFilter;}) : A.models;
  const maxv = Math.max(1, ...rows.map(function(m){return m.u+m.c+m.o;}));
  document.getElementById('modelBars').innerHTML = rows.length ? rows.map(function(m){
    const t=m.u+m.c+m.o;
    return '<div class="row" data-m="'+m.model+'"><div class="name" title="'+m.model+'">'+m.model+'</div>'+
      '<div class="bar"><div style="width:'+(m.u/maxv*100)+'%;background:var(--c1)" title="输入 '+m.u.toLocaleString()+'"></div>'+
      '<div style="width:'+(m.c/maxv*100)+'%;background:var(--c2)" title="缓存 '+m.c.toLocaleString()+'"></div>'+
      '<div style="width:'+(m.o/maxv*100)+'%;background:var(--c3)" title="输出 '+m.o.toLocaleString()+'"></div></div>'+
      '<div class="meta">'+fmt(t)+' · '+m.req.toLocaleString()+' 次</div></div>';
  }).join('') : '<div class="empty">该范围内暂无数据</div>';

  document.getElementById('hitBars').innerHTML = rows.length ? rows.map(function(m){
    const h=(m.u+m.c)? m.c/(m.u+m.c):0;
    const cls = h>=0.8?'':(h>=0.5?'mid':'low');
    return '<div class="row"><div class="name" title="'+m.model+'">'+m.model+'</div>'+
      '<div class="bar"><div style="width:'+(h*100).toFixed(1)+'%;background:var(--ok)"></div></div>'+
      '<div class="meta"><span class="hit '+cls+'">'+pct(h)+'</span></div></div>';
  }).join('') : '<div class="empty">无数据</div>';

  document.getElementById('modelTable').innerHTML = rows.length ? '<table><thead><tr><th>模型</th><th>来源</th><th>请求数</th><th>输入(未缓存)</th><th>缓存输入</th><th>输出</th><th>合计</th><th>命中率</th><th>占比</th></tr></thead><tbody>'+
    rows.map(function(m){
      const t=m.u+m.c+m.o, h=(m.u+m.c)? m.c/(m.u+m.c):0;
      const cls = h>=0.8?'':(h>=0.5?'mid':'low');
      return '<tr><td>'+m.model+'</td><td>'+[...m.sources].join(' + ')+'</td><td class="n">'+m.req.toLocaleString()+'</td>'+
      '<td class="n">'+fmt(m.u)+'</td><td class="n">'+fmt(m.c)+'</td><td class="n">'+fmt(m.o)+'</td>'+
      '<td class="n">'+fmt(t)+'</td><td class="n"><span class="hit '+cls+'">'+pct(h)+'</span></td>'+
      '<td class="n">'+(total?pct(t/total):'-')+'</td></tr>';
    }).join('')+'</tbody></table>' : '<div class="empty">无数据</div>';

  const byDay = new Map();
  for (const r of filtered()){
    if (modelFilter && r[2]!==modelFilter) continue;
    const d=r[0]; const v=byDay.get(d)||{u:0,c:0,o:0}; v.u+=r[4]; v.c+=r[5]; v.o+=r[6]; byDay.set(d,v);
  }
  const ds=[...byDay.keys()].sort().slice(-40);
  const maxDay = Math.max(1, ...ds.map(function(d){const v=byDay.get(d);return v.u+v.c+v.o;}));
  document.getElementById('daily').innerHTML = ds.length ? '<div class="day">'+ds.map(function(d){
    const v=byDay.get(d), t=v.u+v.c+v.o;
    return '<div class="col" title="'+d+' 合计 '+t.toLocaleString()+'（未缓存 '+v.u.toLocaleString()+' / 缓存 '+v.c.toLocaleString()+' / 输出 '+v.o.toLocaleString()+'）">'+
      '<b style="height:'+(v.o/maxDay*100)+'%;background:var(--c3)"></b>'+
      '<b style="height:'+(v.c/maxDay*100)+'%;background:var(--c2)"></b>'+
      '<b style="height:'+(v.u/maxDay*100)+'%;background:var(--c1)"></b></div>';
  }).join('')+'</div><div class="dayx">'+ds.map(function(d){return '<div>'+d.slice(5)+'</div>';}).join('')+'</div>' : '<div class="empty">无数据</div>';
}

document.addEventListener('click', function(e){
  const t=e.target.closest('[data-r],[data-s],[data-clear],.row[data-m]');
  if(!t) return;
  if(t.dataset.r){ range=t.dataset.r; }
  else if(t.dataset.s){ srcFilter=t.dataset.s; }
  else if(t.dataset.clear){ modelFilter=null; }
  else if(t.classList.contains('row')){ modelFilter = modelFilter===t.dataset.m? null : t.dataset.m; }
  render();
});
render();
</script></body></html>"""
    html = html.replace("__DATA__", js_data)
    with open(OUT, "w", encoding="utf-8") as f:
        f.write(html)
    tot = sum(v[1] + v[2] + v[3] for v in data.values())
    print("已生成:", OUT)
    print(f"记录 {len(records)} 条，总量 {tot/1e9:.2f}B，Codex 会话 {ncx}，WorkBuddy 文件 {nwb}")


if __name__ == "__main__":
    main()
