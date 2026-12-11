// HSR 4.7.55 Battle Simulator Frontend (Vanilla JS)
// Talks to Rust HTTP API: /api/simulate, /api/interactive/{start,act,ult,undo,auto-rest}

const CHAR_COLORS = {
  "1514": "#5ec8ff",
  "1515": "#b57dff",
  "1512": "#4fd9a8",
  "1217": "#7ee39b",
  "__sharkboo__": "#47a8bd",
  "__robins_servant__": "#39d9c8",
  "__robins_countdown__": "#ff6b81",
};

const ELEM_ZH = {
  Physical: "物理",
  Fire: "火",
  Ice: "冰",
  Thunder: "雷",
  Wind: "风",
  Quantum: "量子",
  Imaginary: "虚数",
};

const DMG_TYPE_ZH = {
  Normal: "常规伤害",
  Break: "弱点击破",
  SuperBreak: "超击破",
  Dot: "持续伤害",
  Elation: "欢愉伤害",
  True: "真实伤害",
};

const SKILL_TYPE_ZH = {
  Normal: "普攻",
  EnhancedNormal: "强化普攻",
  Skill: "战技",
  Ultra: "终结技",
  FollowUp: "追加攻击",
  MemospriteSkill: "忆灵技",
  Technique: "秘技",
  Additional: "附加",
};

let currentReport = null;
let interactiveActive = false;
let activeTab = "auto";
let currentFreesrSource = "8-cost-freesr-data.json";

const $ = (id) => document.getElementById(id);

function fmtInt(n) {
  return Math.round(n || 0).toLocaleString("zh-CN");
}

function fmtShort(n) {
  const v = Number(n || 0);
  if (v >= 1e8) return (v / 1e8).toFixed(3) + " 亿";
  if (v >= 1e4) return (v / 1e4).toFixed(2) + " 万";
  return Math.round(v).toLocaleString("zh-CN");
}

function fmtPct(v, digits = 1) {
  return ((v || 0) * 100).toFixed(digits) + "%";
}

function escHtml(s) {
  return String(s ?? "")
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function buildConfigFromUI() {
  const qpqSel = $("cfgQpqMode").value;
  let qpq_mode;
  if (qpqSel === "priority") {
    qpq_mode = { kind: "PriorityList", priority: ["1514", "1515", "1512"] };
  } else if (qpqSel === "lowest") {
    qpq_mode = { kind: "LowestEnergyRatio" };
  } else {
    qpq_mode = { kind: "SeededRandom" };
  }

  return {
    max_av: Math.max(50, Number($("cfgMaxAv").value) || 300),
    enemy_preset: $("cfgEnemyPreset") ? $("cfgEnemyPreset").value : "BlackTideArcher4032050",
    enemy_count: Number($("cfgEnemyCount").value) || 1,
    enemy_level: Math.max(1, Number($("cfgEnemyLevel").value) || 95),
    enemy_toughness: Math.max(0, Number($("cfgToughness").value) || 0),
    enemy_speed: Math.max(0, Number($("cfgEnemySpeed").value) || 0),
    all_weakness: $("cfgAllWeakness").checked,
    non_weak_resistance: 0.2,
    use_techniques: $("cfgUseTech").checked,
    crit_mode: $("cfgCritMode").value,
    qpq_mode,
    rng_seed: Math.max(1, Number($("cfgSeed").value) || 42),
    rank_overrides: {
      "1514": Number($("rank1514").value),
      "1515": Number($("rank1515").value),
      "1512": Number($("rank1512").value),
      "1217": Number($("rank1217").value),
    },
    robins_ult_target: $("cfgRobinsTarget").value,
  };
}

async function apiPost(path, payload) {
  const res = await fetch(path, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: payload !== undefined ? JSON.stringify(payload) : "{}",
  });
  const data = await res.json().catch(() => ({ error: "无法解析服务器响应" }));
  if (!res.ok) {
    throw new Error(data.error || `HTTP ${res.status}`);
  }
  return data;
}

function switchTab(tab) {
  activeTab = tab;
  document.querySelectorAll(".tab-btn").forEach((b) => {
    b.classList.toggle("active", b.dataset.tab === tab);
  });
  document.querySelectorAll(".tab-panel").forEach((p) => {
    p.classList.toggle("active", p.id === `tab-${tab}`);
  });
}

function renderAll(report) {
  currentReport = report;
  renderKpis(report);
  renderShareAndCards(report);
  renderTimeline(report);
  renderLogTable(report, $("logTableBody"), true);
  renderInteractive(report);
  renderPanelsAndBuffs(report);
}

function renderKpis(report) {
  $("kpiTotalDmg").textContent = fmtShort(report.total_damage);
  $("kpiTotalDmgExact").textContent = `精确值：${fmtInt(report.total_damage)}`;

  $("kpiDpav").textContent = fmtShort(report.dpav);
  $("kpiAvProgress").textContent = `${report.total_av.toFixed(2)} / ${report.max_av.toFixed(0)} AV${
    report.finished ? " (已完成)" : " (进行中)"
  }`;

  const g = report.gold;
  if (g) {
    $("kpiGoldCost").textContent = g.display || `${g.hidden_gold}金`;
    $("kpiGoldSub").textContent = `${g.hidden_gold}-cost ｜ 原金 ${g.gold_count} · 隐去 ${g.hidden_gold_delta} · 常驻 ${g.permanent_gold}`;
  }

  const e0 = report.enemies && report.enemies[0];
  if (e0) {
    const brokenCnt = report.enemies.filter((e) => e.is_broken).length;
    const statusExtras = [];
    if (e0.frozen_by) statusExtras.push("冻结");
    if (e0.entanglement_by) statusExtras.push(`纠缠${e0.entanglement_by[1]}层`);
    if (e0.atk_down_turns > 0) statusExtras.push(`降攻${e0.atk_down_turns}T`);
    const extraStr = statusExtras.length ? ` · ${statusExtras.join("/")}` : "";
    $("kpiDummyStatus").textContent =
      e0.max_toughness <= 0
        ? `${e0.name} · 常驻击破`
        : brokenCnt > 0
        ? `${e0.name} · 已击破(${brokenCnt}/${report.enemies.length})${extraStr}`
        : `${e0.name} · 韧${Math.round(e0.current_toughness)}/${Math.round(e0.max_toughness)}${extraStr}`;
  }
  $("kpiSpStatus").textContent = `SP: ${report.sp} / 5 ｜ 共 ${report.logs.length} 条战斗事件`;

  const ellenCharge = report.ellen ? report.ellen.charge_points : 0;
  const r = report.robins || {};
  const maxH = (report.characters.find((c) => c.char_id === "1512")?.rank ?? 2) >= 2 ? 70 : 50;
  $("kpiMechStatus").textContent = `咬合力 ${ellenCharge}/6 ｜ ${
    r.in_fever ? "🔥 Fever" : `乐手 ${r.member_count || 0}/3`
  }`;
  $("kpiMechSub").textContent = `气氛 ${(r.hyper_value || 0).toFixed(1)}/${maxH} · 律动 ${
    r.rhythm_stacks || 0
  }/12 · E1记录 ${fmtShort(r.e1_recorded_damage || 0)}`;
}

function renderShareAndCards(report) {
  const shareBar = $("shareBar");
  const cards = $("charCards");
  shareBar.innerHTML = "";
  cards.innerHTML = "";

  for (const c of report.characters) {
    const pct = (c.damage_share * 100).toFixed(2);
    const seg = document.createElement("div");
    seg.className = "share-seg";
    seg.style.width = `${Math.max(c.damage_share * 100, c.total_damage > 0 ? 0.8 : 0)}%`;
    seg.style.background = CHAR_COLORS[c.char_id] || "#5ec8ff";
    seg.title = `${c.name}: ${fmtInt(c.total_damage)} (${pct}%)`;
    shareBar.appendChild(seg);

    const ePct = c.max_energy > 0 ? Math.min(100, (c.energy / c.max_energy) * 100) : 0;
    const card = document.createElement("div");
    card.className = "char-card";
    card.dataset.cid = c.char_id;
    card.style.cursor = "pointer";
    card.title = "点击查看角色详细面板与当前生效增益";
    card.innerHTML = `
      <div class="char-top">
        <span class="char-name">${escHtml(c.name)} <small style="color:var(--muted)">E${c.rank}</small></span>
        <span class="char-share">${pct}%</span>
      </div>
      <div class="char-meta">${escHtml(c.lightcone)}</div>
      <div class="char-dmg">${fmtShort(c.total_damage)}</div>
      <div class="char-dpav">${fmtInt(c.total_damage)} ｜ DPAV ${fmtInt(c.dps_per_av)}</div>
      <div class="energy-bar-wrap"><div class="energy-bar-fill" style="width:${ePct.toFixed(1)}%"></div></div>
      <div class="energy-label">
        <span>能量 ${c.energy.toFixed(1)} / ${c.max_energy.toFixed(0)}</span>
        <span>${c.ult_ready ? "🌟 终结技就绪" : `${c.active_buffs.length} 个增益`}</span>
      </div>
      ${
        c.max_hp > 0
          ? `<div class="energy-label" style="margin-top:3px;font-size:11px;color:var(--muted)">
              <span>HP ${Math.round(c.current_hp)}/${Math.round(c.max_hp)}${
                c.erosion_hp > 0.5 ? ` · <span style="color:#ff7b9c">侵蚀 ${Math.round(c.erosion_hp)}</span>` : ""
              }</span>
              <span>${c.has_huanxin ? '<span style="color:var(--gold);font-weight:700">✨ 焕新+50%</span>' : ""}</span>
            </div>`
          : ""
      }
    `;
    card.addEventListener("click", () => switchTab("panels"));
    cards.appendChild(card);
  }
}

function renderTimeline(report) {
  const container = $("timelineContainer");
  const maxAv = Math.max(report.max_av || 300, report.total_av || 1, 1);

  const lanes = [
    { id: "1514", label: "艾莲", color: CHAR_COLORS["1514"] },
    { id: "1515", label: "耀嘉音", color: CHAR_COLORS["1515"] },
    { id: "1512", label: "知更鸟•晴歌", color: CHAR_COLORS["1512"] },
    { id: "1217", label: "藿藿", color: CHAR_COLORS["1217"] },
    { id: "__sharkboo__", label: "鲨牙布", color: CHAR_COLORS["__sharkboo__"] },
    { id: "__robins_servant__", label: "晴空乐手 / 倒计时", color: CHAR_COLORS["__robins_servant__"] },
    { id: "__enemy__", label: "敌方行动", color: "#ff5c7c" },
  ];

  const laneIdx = (actorId, actionKind) => {
    if (actionKind === "enemy" || (actorId && (actorId.startsWith("enemy_") || actorId.startsWith("dummy_")))) return 6;
    if (actorId === "__robins_countdown__") return 5;
    const i = lanes.findIndex((l) => l.id === actorId);
    return i >= 0 ? i : 5;
  };

  const leftPad = 120;
  const rightPad = 24;
  const topPad = 26;
  const laneH = 34;
  const width = 980;
  const plotW = width - leftPad - rightPad;
  const height = topPad + lanes.length * laneH + 22;

  const xOf = (av) => leftPad + (Math.min(Math.max(av, 0), maxAv) / maxAv) * plotW;

  const interesting = report.logs.filter(
    (l) =>
      l.total_damage > 0 ||
      l.action_kind === "ultra" ||
      l.action_kind === "skill" ||
      l.action_kind === "countdown" ||
      l.action_kind === "technique" ||
      l.action_kind === "enemy"
  );

  // Offset overlapping events at the same AV on the same lane slightly in Y
  const laneAvCounts = new Map();
  let svg = `<svg viewBox="0 0 ${width} ${height}" width="100%" height="${height}" style="display:block;min-width:720px;">`;

  // Vertical AV grid lines
  const step = maxAv <= 150 ? 25 : maxAv <= 400 ? 50 : 100;
  for (let av = 0; av <= maxAv + 0.01; av += step) {
    const x = xOf(av);
    svg += `<line x1="${x.toFixed(1)}" y1="${topPad - 6}" x2="${x.toFixed(1)}" y2="${
      height - 16
    }" stroke="#253355" stroke-dasharray="3,3" stroke-width="1"/>`;
    svg += `<text x="${x.toFixed(1)}" y="14" fill="#8ea0c5" font-size="11" text-anchor="middle">${av} AV</text>`;
  }

  // Lanes
  lanes.forEach((lane, idx) => {
    const y = topPad + idx * laneH;
    svg += `<rect x="${leftPad}" y="${y}" width="${plotW}" height="${laneH - 4}" rx="4" fill="${
      idx % 2 === 0 ? "rgba(255,255,255,0.02)" : "rgba(255,255,255,0.04)"
    }"/>`;
    svg += `<text x="${leftPad - 10}" y="${y + 19}" fill="${lane.color}" font-size="12" font-weight="600" text-anchor="end">${escHtml(
      lane.label
    )}</text>`;
  });

  // Event markers
  const maxHitDmg = Math.max(1, ...interesting.map((l) => l.total_damage));
  for (const log of interesting) {
    const li = laneIdx(log.actor_id, log.action_kind);
    const key = `${li}_${Math.round(log.av * 2)}`;
    const dup = laneAvCounts.get(key) || 0;
    laneAvCounts.set(key, dup + 1);

    const cx = xOf(log.av) + (dup % 3) * 3.5;
    const baseCy = topPad + li * laneH + (laneH - 4) / 2;
    const cy = baseCy + (dup === 0 ? 0 : dup % 2 === 1 ? -7 : 7);

    const isUltOrChain = log.action_kind === "ultra" || log.action_kind === "chain";
    const fill =
      log.action_kind === "enemy"
        ? "#ff5c7c"
        : log.actor_id === "__robins_countdown__"
        ? "#ff6b81"
        : isUltOrChain
        ? "#f4c45a"
        : CHAR_COLORS[log.actor_id] || "#5ec8ff";

    const r =
      log.total_damage > 0
        ? 4.2 + 5.8 * Math.sqrt(log.total_damage / maxHitDmg)
        : log.action_kind === "ultra"
        ? 6.2
        : 4.0;

    const tip = `[${log.av.toFixed(2)} AV] ${log.actor_name} · ${log.skill_name}${
      log.total_damage > 0 ? ` · 伤害 ${fmtInt(log.total_damage)}` : ""
    }`;

    if (log.action_kind === "ultra") {
      // Diamond marker for Ultimates
      svg += `<polygon class="tl-node" data-log-index="${log.index}" points="${cx.toFixed(1)},${(
        cy - r
      ).toFixed(1)} ${(cx + r).toFixed(1)},${cy.toFixed(1)} ${cx.toFixed(1)},${(cy + r).toFixed(
        1
      )} ${(cx - r).toFixed(1)},${cy.toFixed(1)}" fill="${fill}" stroke="#0b0f1a" stroke-width="1.2" style="cursor:pointer;"><title>${escHtml(
        tip
      )}</title></polygon>`;
    } else {
      svg += `<circle class="tl-node" data-log-index="${log.index}" cx="${cx.toFixed(1)}" cy="${cy.toFixed(
        1
      )}" r="${r.toFixed(1)}" fill="${fill}" fill-opacity="0.88" stroke="#0b0f1a" stroke-width="1.1" style="cursor:pointer;"><title>${escHtml(
        tip
      )}</title></circle>`;
    }
  }

  svg += "</svg>";
  container.innerHTML = svg;

  container.querySelectorAll(".tl-node").forEach((el) => {
    el.addEventListener("click", () => {
      const idx = Number(el.dataset.logIndex);
      const log = report.logs.find((l) => l.index === idx);
      if (log) openBreakdownModal(log);
    });
  });
}

function actionTagHtml(kind) {
  const map = {
    ultra: ["终结技", "tag-ultra"],
    chain: ["零号连线", "tag-chain"],
    enhanced_basic: ["强化普攻", "tag-eb"],
    skill: ["战技", "tag-skill"],
    basic: ["普攻", "tag-basic"],
    follow_up: ["追击", "tag-fua"],
    memo_skill: ["忆灵技", "tag-fua"],
    countdown: ["倒计时", "tag-countdown"],
    technique: ["秘技", "tag-skill"],
    talent: ["天赋", "tag-basic"],
    lightcone: ["光锥", "tag-basic"],
    passive: ["被动", "tag-basic"],
    enemy: ["敌方", "tag-countdown"],
  };
  const [label, cls] = map[kind] || [kind, "tag-basic"];
  return `<span class="tag ${cls}">${escHtml(label)}</span>`;
}

function renderLogTable(report, tbody, applyFilters) {
  tbody.innerHTML = "";
  const filterActor = applyFilters ? $("logActorFilter").value : "all";
  const dmgOnly = applyFilters ? $("logDmgOnly").checked : false;

  const logs = report.logs.filter((l) => {
    if (filterActor === "__enemy__") {
      if (l.action_kind !== "enemy") return false;
    } else if (filterActor !== "all" && l.actor_id !== filterActor) {
      return false;
    }
    if (dmgOnly && l.total_damage <= 0) return false;
    return true;
  });

  const frag = document.createDocumentFragment();
  for (const l of logs) {
    const tr = document.createElement("tr");
    if (l.hits && l.hits.length > 0) {
      tr.className = "clickable";
      tr.addEventListener("click", () => openBreakdownModal(l));
    }
    const color = l.action_kind === "enemy" ? "#ff5c7c" : CHAR_COLORS[l.actor_id] || "#e8eefc";
    const energyStr =
      l.energy_max > 0 ? `${l.energy_after.toFixed(1)}/${l.energy_max.toFixed(0)}` : "-";
    tr.innerHTML = `
      <td style="color:var(--muted)">${l.index}</td>
      <td class="num" style="color:var(--muted)">${l.av.toFixed(2)}</td>
      <td style="color:${color};font-weight:600">${escHtml(l.actor_name)}</td>
      <td>${actionTagHtml(l.action_kind)}${escHtml(l.skill_name)}</td>
      <td style="color:var(--muted)">${l.sp_before}→${l.sp_after}</td>
      <td style="color:var(--muted)">${energyStr}</td>
      <td class="num ${l.total_damage > 0 ? "dmg-cell" : ""}">${
      l.total_damage > 0 ? fmtInt(l.total_damage) : "-"
    }</td>
      <td style="color:var(--muted);font-size:11.5px">${escHtml((l.notes || []).join("；"))}</td>
    `;
    frag.appendChild(tr);
  }
  tbody.appendChild(frag);
}

function openBreakdownModal(log) {
  $("modalTitle").textContent = `#${log.index} · ${log.actor_name} — ${log.skill_name}`;
  $("modalSub").textContent = `AV ${log.av.toFixed(2)} ｜ 总伤害 ${fmtInt(log.total_damage)} ｜ 共 ${
    (log.hits || []).length
  } 段结算${log.notes && log.notes.length ? " ｜ " + log.notes.join("；") : ""}`;

  const body = $("modalBody");
  body.innerHTML = "";

  if (!log.hits || log.hits.length === 0) {
    body.innerHTML = `<div class="hit-card"><p style="color:var(--muted)">本次行动未造成伤害（纯辅助 / 回复 / 状态刷新事件）。</p></div>`;
  } else {
    for (const h of log.hits) {
      const bd = h.breakdown;
      const card = document.createElement("div");
      card.className = "hit-card";
      const elemName = ELEM_ZH[h.element] || h.element;
      const dType = DMG_TYPE_ZH[h.damage_type] || h.damage_type;
      const sType = SKILL_TYPE_ZH[h.skill_type] || h.skill_type;

      let zonesHtml = "";
      if (bd.damage_type === "True") {
        zonesHtml = `
          <div class="zone-box"><div class="zl">伤害来源 (${escHtml(bd.base_stat_label)})</div><div class="zv">${fmtInt(bd.base_stat_value)}</div><div class="zs">真实伤害无视防御/抗性/暴击</div></div>
          <div class="zone-box"><div class="zl">真伤倍率</div><div class="zv">${fmtPct(bd.skill_multiplier, 1)}</div><div class="zs">${escHtml(bd.note)}</div></div>
          <div class="zone-box"><div class="zl">最终真实伤害</div><div class="zv" style="color:var(--gold)">${fmtInt(bd.final_damage)}</div><div class="zs">归属：${escHtml(h.source_name)}</div></div>
        `;
      } else if (bd.damage_type === "Break" || bd.damage_type === "Dot") {
        zonesHtml = `
          <div class="zone-box"><div class="zl">击破基础区</div><div class="zv">${fmtInt(bd.base_value)}</div><div class="zs">${escHtml(bd.base_stat_label)} × ${bd.skill_multiplier.toFixed(2)}</div></div>
          <div class="zone-box"><div class="zl">击破特攻区</div><div class="zv">×${bd.break_effect_zone.toFixed(3)}</div><div class="zs">BE ${fmtPct(bd.break_effect_zone - 1, 1)}</div></div>
          <div class="zone-box"><div class="zl">易伤区</div><div class="zv">×${bd.vuln_zone.toFixed(3)}</div><div class="zs">+${fmtPct(bd.vuln_total, 1)}</div></div>
          <div class="zone-box"><div class="zl">减伤区</div><div class="zv">×${bd.reduction_zone.toFixed(2)}</div><div class="zs">${bd.reduction_zone >= 0.99 ? "已击破 1.0" : "未击破 0.9"}</div></div>
          <div class="zone-box"><div class="zl">防御区</div><div class="zv">×${bd.def_zone.toFixed(4)}</div><div class="zs">无视${fmtPct(bd.def_ignore, 1)} / 减防${fmtPct(bd.def_reduce, 1)}</div></div>
          <div class="zone-box"><div class="zl">抗性区</div><div class="zv">×${bd.res_zone.toFixed(3)}</div><div class="zs">抗性${fmtPct(bd.res_base, 0)} - 穿透${fmtPct(bd.res_pen, 1)}</div></div>
          <div class="zone-box"><div class="zl">最终伤害</div><div class="zv" style="color:var(--gold)">${fmtInt(bd.final_damage)}</div><div class="zs">${escHtml(bd.note)}</div></div>
        `;
      } else {
        const effDef = Math.min(1, bd.def_ignore + bd.def_reduce);
        zonesHtml = `
          <div class="zone-box"><div class="zl">基础区 (${escHtml(bd.base_stat_label)})</div><div class="zv">${fmtInt(bd.base_value)}</div><div class="zs">${fmtInt(bd.base_stat_value)} × ${fmtPct(bd.skill_multiplier, 0)}</div></div>
          <div class="zone-box"><div class="zl">增伤区</div><div class="zv">×${bd.dmg_zone.toFixed(3)}</div><div class="zs">+${fmtPct(bd.dmg_bonus_total, 1)}</div></div>
          <div class="zone-box"><div class="zl">易伤区</div><div class="zv">×${bd.vuln_zone.toFixed(3)}</div><div class="zs">+${fmtPct(bd.vuln_total, 1)}</div></div>
          <div class="zone-box"><div class="zl">减伤区</div><div class="zv">×${bd.reduction_zone.toFixed(2)}</div><div class="zs">${bd.reduction_zone >= 0.99 ? "已击破 1.0" : "未击破 0.9"}</div></div>
          <div class="zone-box"><div class="zl">抗性区</div><div class="zv">×${bd.res_zone.toFixed(3)}</div><div class="zs">抗${fmtPct(bd.res_base, 0)} 穿${fmtPct(bd.res_pen, 1)}</div></div>
          <div class="zone-box"><div class="zl">防御区</div><div class="zv">×${bd.def_zone.toFixed(4)}</div><div class="zs">无视${fmtPct(bd.def_ignore, 1)} (生效${fmtPct(effDef, 1)})</div></div>
          <div class="zone-box"><div class="zl">暴击区</div><div class="zv">×${bd.crit_zone.toFixed(3)}</div><div class="zs">CR ${fmtPct(bd.crit_rate, 1)} / CD ${fmtPct(bd.crit_dmg, 1)}</div></div>
        `;
      }

      card.innerHTML = `
        <div class="hit-head">
          <div>
            <strong>${escHtml(h.skill_name)}</strong>
            <span class="tag tag-basic" style="margin-left:6px">${escHtml(sType)} · ${escHtml(elemName)} · ${escHtml(dType)}</span>
            <span style="color:var(--muted);font-size:11.5px">目标 ${escHtml(h.target_id)}</span>
          </div>
          <div style="font-size:15px;font-weight:800;color:var(--gold)">${fmtInt(h.damage)}</div>
        </div>
        <div class="hit-zones">${zonesHtml}</div>
      `;
      body.appendChild(card);
    }
  }

  $("breakdownModal").classList.remove("hidden");
}

function getDynamicSkillLabels(report, cid) {
  if (cid === "1514") {
    const ch = report.ellen ? report.ellen.charge_points : 0;
    const basic = ch >= 3 ? `Q 冰海潜游式 (消耗${ch}点咬合力)` : "Q 利齿修剪法 (+1 SP)";
    return { basic, skill: "E 暴风雪特调 (-1 SP, +1咬合力)" };
  }
  if (cid === "1515") {
    const astra = report.characters.find((c) => c.char_id === "1515");
    const hasEnh = astra && astra.active_buffs.some((b) => b.key === "astra_skill02_host");
    const basic = hasEnh ? "Q 高歌，倾落华彩 (+1 SP, 50基础充能)" : "Q 旋足，跃动轻音 (+1 SP)";
    return { basic, skill: "E 虹光为你闪耀 (-1 SP, 全队加攻)" };
  }
  if (cid === "1512") {
    const alive = report.robins && report.robins.servant_alive;
    return {
      basic: "Q 音浪，为海风定调 (+1 SP)",
      skill: alive ? "E 盛夏是灵魂的乐手 (-1 SP, +6气氛)" : "E 盛夏是灵魂的乐手 (-1 SP, 召唤贝茜)",
    };
  }
  if (cid === "1217") {
    return {
      basic: "Q 令旗•征风召雨 (+1 SP)",
      skill: "E 灵符•保命护身 (-1 SP, 刷新4T禳命)",
    };
  }
  return { basic: "Q 普攻", skill: "E 战技 (-1 SP)" };
}

function renderInteractive(report) {
  const banner = $("turnBanner");
  const btnBasic = $("btnActBasic");
  const btnSkill = $("btnActSkill");
  const btnUndo = $("btnUndo");
  const btnAutoRest = $("btnAutoRest");
  const ultBar = $("ultBar");
  const spOrbs = $("spOrbs");
  const queueList = $("actionQueueList");

  btnUndo.disabled = !interactiveActive || !report.can_undo;
  btnAutoRest.disabled = !interactiveActive || report.finished;

  if (!interactiveActive) {
    banner.textContent = "点击顶部「🎮 开启交互排轴」即可按回合手动操作普攻/战技与随时插队终结技";
    btnBasic.disabled = true;
    btnSkill.disabled = true;
  } else if (report.finished) {
    banner.textContent = `✅ 已到达 ${report.max_av.toFixed(0)} AV！总伤害 ${fmtShort(
      report.total_damage
    )}（精确 ${fmtInt(report.total_damage)}）— 可点击「撤销上一步」回退调整排轴`;
    btnBasic.disabled = true;
    btnSkill.disabled = true;
  } else if (report.pending_actor) {
    const [cid] = report.pending_actor;
    const c = report.characters.find((x) => x.char_id === cid);
    const labels = getDynamicSkillLabels(report, cid);
    banner.textContent = `⏳ 当前回合 [${report.total_av.toFixed(2)} AV]：${
      c ? c.name : cid
    } 行动（快捷键 Q=普攻 / E=战技 / 1~4=插大）`;
    btnBasic.textContent = labels.basic;
    btnSkill.textContent = labels.skill;
    btnBasic.disabled = false;
    btnSkill.disabled = report.sp <= 0;
  } else {
    banner.textContent = `当前 AV: ${report.total_av.toFixed(2)}`;
    btnBasic.disabled = true;
    btnSkill.disabled = true;
  }

  // SP orbs
  spOrbs.innerHTML = "";
  for (let i = 0; i < 5; i++) {
    const orb = document.createElement("div");
    orb.className = "sp-orb" + (i < report.sp ? " filled" : "");
    spOrbs.appendChild(orb);
  }
  $("spText").textContent = `${report.sp} / 5`;

  // Ult bar
  ultBar.innerHTML = "";
  const robinsTargetName =
    report.characters.find((x) => x.char_id === $("cfgRobinsTarget").value)?.name || "艾莲";
  report.characters.forEach((c, idx) => {
    const btn = document.createElement("button");
    btn.className = "ult-btn" + (c.ult_ready ? " ready" : "");
    btn.disabled = !interactiveActive || report.finished || !c.ult_ready;
    const extra = c.char_id === "1512" ? ` → ${robinsTargetName}` : "";
    btn.innerHTML = `
      <div class="u-name">[${idx + 1}] ${escHtml(c.name)}${escHtml(extra)}</div>
      <div class="u-energy">${c.energy.toFixed(1)} / ${c.max_energy.toFixed(0)}</div>
    `;
    btn.addEventListener("click", () => castInteractiveUlt(c.char_id));
    ultBar.appendChild(btn);
  });

  // Live action queue
  queueList.innerHTML = "";
  const activeQueue = (report.queue || []).filter((q) => !q.paused);
  const pausedQueue = (report.queue || []).filter((q) => q.paused);
  activeQueue.forEach((q, idx) => {
    const div = document.createElement("div");
    div.className = "queue-item" + (idx === 0 ? " first" : "");
    const color = q.kind === "Enemy" ? "#ff5c7c" : CHAR_COLORS[q.unit_id] || "#e8eefc";
    div.innerHTML = `
      <div>
        <span style="color:${color};font-weight:700">${escHtml(q.name)}</span>
        <span style="color:var(--muted);font-size:11px;margin-left:6px">${q.speed.toFixed(1)} 速</span>
      </div>
      <div class="queue-av">${q.current_av.toFixed(2)} AV</div>
    `;
    queueList.appendChild(div);
  });
  for (const q of pausedQueue) {
    const div = document.createElement("div");
    div.className = "queue-item";
    div.style.opacity = "0.55";
    div.innerHTML = `
      <div>
        <span>${escHtml(q.name)}</span>
        <span style="color:var(--muted);font-size:11px;margin-left:6px">Fever 期间暂离行动条</span>
      </div>
      <div class="queue-av">暂停</div>
    `;
    queueList.appendChild(div);
  }

  renderLogTable(report, $("interactiveLogBody"), false);
}

function renderPanelsAndBuffs(report) {
  const tbody = $("panelTableBody");
  const gearPanels = $("gearPanels");
  const buffPanels = $("buffPanels");
  tbody.innerHTML = "";
  if (gearPanels) gearPanels.innerHTML = "";
  buffPanels.innerHTML = "";

  const hintEl = $("panelSourceHint");
  if (hintEl) {
    hintEl.textContent = `当前数据源：${currentFreesrSource} ｜ 面板完全由当前导入的 freesr-data.json（等级/突破/已解锁行迹/光锥/遗器主副词条）与 HSR 4.7.55 基础表实时计算。`;
  }

  for (const c of report.characters) {
    const ooc = c.out_of_combat_panel;
    const cur = c.current_panel;
    const sk = c.skill_levels || {};
    const skStr = sk.memo_skill
      ? `${sk.basic}/${sk.skill}/${sk.ultra}/${sk.talent} · 忆${sk.memo_skill}/${sk.memo_talent}`
      : `${sk.basic ?? 6}/${sk.skill ?? 10}/${sk.ultra ?? 10}/${sk.talent ?? 10}`;
    const tr = document.createElement("tr");
    const color = CHAR_COLORS[c.char_id] || "#e8eefc";
    tr.innerHTML = `
      <td style="color:${color};font-weight:700">${escHtml(c.name)} <small style="color:var(--muted)">Lv${c.level ?? 80}</small></td>
      <td>${escHtml(c.lightcone)} · E${c.rank}<div style="font-size:11px;color:var(--muted)">技能 ${escHtml(skStr)}</div></td>
      <td class="num">${Math.floor(ooc.hp)} <span style="color:var(--muted)">/ ${Math.floor(cur.hp)}</span></td>
      <td class="num">${Math.round(ooc.atk)} <span style="color:var(--gold)">/ ${Math.round(cur.atk)}</span></td>
      <td class="num">${Math.round(ooc.defense)} <span style="color:var(--muted)">/ ${Math.round(cur.defense)}</span></td>
      <td class="num">${ooc.spd.toFixed(1)} <span style="color:var(--ice)">/ ${cur.spd.toFixed(1)}</span></td>
      <td class="num">
        <div>${fmtPct(ooc.crit_rate, 1)} / ${fmtPct(ooc.crit_dmg, 1)}</div>
        <div style="font-size:11px;color:var(--gold)">战内 ${fmtPct(cur.crit_rate, 1)} / ${fmtPct(cur.crit_dmg, 1)}</div>
      </td>
      <td class="num">${fmtPct(cur.energy_regen, 1)} / ${fmtPct(cur.effect_res, 1)}</td>
    `;
    tbody.appendChild(tr);

    if (gearPanels) {
      const gCard = document.createElement("div");
      gCard.className = "gear-card";
      const setsArr = Object.entries(c.relic_sets || {}).map(
        ([sid, cnt]) => `${cnt}×${(c.relic_set_names && c.relic_set_names[sid]) || sid}(${sid})`
      );
      const pieces = c.relic_pieces || [];
      const rowsHtml = pieces.length
        ? pieces
            .map(
              (p) => `
            <div class="relic-row">
              <span class="relic-slot">${escHtml(p.slot_name)}+${p.level}</span>
              <span class="relic-main">${escHtml(p.main_label)}</span>
              <span class="relic-subs">${escHtml((p.subs_label || []).join(" · "))}</span>
            </div>`
            )
            .join("")
        : `<div class="hint">未装备遗器</div>`;
      gCard.innerHTML = `
        <div class="gear-head">
          <strong style="color:${color}">${escHtml(c.name)} Lv${c.level ?? 80} · E${c.rank}</strong>
          <span class="hint">${escHtml(c.lightcone)}</span>
        </div>
        <div class="gear-sets">${setsArr.length ? escHtml(setsArr.join(" + ")) : "无套装"}</div>
        <div class="relic-list">${rowsHtml}</div>
      `;
      gearPanels.appendChild(gCard);
    }

    const box = document.createElement("div");
    box.className = "buff-box";
    const chips = c.active_buffs.length
      ? c.active_buffs
          .map((b) => {
            const dur = b.permanent ? "常驻/光环" : `${b.remaining_turns}回合`;
            const st = b.stacks > 1 ? ` ×${b.stacks}` : "";
            return `<span class="buff-chip">${escHtml(b.name)}${st} <small style="color:var(--muted)">(${dur})</small></span>`;
          })
          .join("")
      : `<span class="hint">当前无生效增益</span>`;
    box.innerHTML = `
      <div style="display:flex;justify-content:space-between;align-items:center">
        <strong style="color:${color}">${escHtml(c.name)} (E${c.rank})</strong>
        <span class="hint">抗穿 ${fmtPct(cur.res_pen, 1)} ｜ 普攻无视防 ${fmtPct(
      cur.def_ignore_all + cur.def_ignore_basic + cur.def_ignore_enhanced_basic,
      1
    )}</span>
      </div>
      <div class="buff-chips">${chips}</div>
    `;
    buffPanels.appendChild(box);
  }
}

function setFreesrStatus(text, kind = "") {
  const el = $("freesrStatusText");
  if (!el) return;
  el.textContent = text;
  el.className = "import-status" + (kind ? " " + kind : "");
}

function syncRanksFromMap(ranks) {
  if (!ranks) return;
  for (const cid of ["1514", "1515", "1512", "1217"]) {
    const sel = $(`rank${cid}`);
    if (sel && ranks[cid] !== undefined) {
      sel.value = String(ranks[cid]);
    }
  }
}

async function importFreesrFile(file) {
  if (!file) return;
  setFreesrStatus(`正在导入 ${file.name}...`);
  try {
    const raw_json = await file.text();
    const cfg = buildConfigFromUI();
    cfg.rank_overrides = {};
    const persist = Boolean($("cfgPersistFreesr") && $("cfgPersistFreesr").checked);
    const resp = await apiPost("/api/freesr/import", {
      filename: file.name,
      raw_json,
      persist,
      config: cfg,
    });
    currentFreesrSource = resp.source || file.name;
    syncRanksFromMap(resp.ranks);
    interactiveActive = false;
    renderAll(resp.report);

    const summary = (resp.report.characters || [])
      .map((c) => `${c.name} E${c.rank}(HP ${Math.floor(c.out_of_combat_panel.hp)})`)
      .join(" / ");
    setFreesrStatus(
      `✅ 已导入 ${currentFreesrSource}${resp.persisted ? "（已覆盖保存本地文件）" : ""}：${summary}`,
      "ok"
    );
    switchTab("panels");
  } catch (err) {
    setFreesrStatus(`❌ 导入失败：${err.message}`, "err");
    alert("导入 freesr-data.json 失败：" + err.message);
  }
}

async function resetFreesrToDisk() {
  try {
    const cfg = buildConfigFromUI();
    cfg.rank_overrides = {};
    const resp = await apiPost("/api/freesr/reset", { config: cfg });
    currentFreesrSource = resp.source || "8-cost-freesr-data.json";
    syncRanksFromMap(resp.ranks);
    interactiveActive = false;
    renderAll(resp.report);
    setFreesrStatus(`已恢复默认磁盘文件：${currentFreesrSource}`, "ok");
  } catch (err) {
    setFreesrStatus(`❌ 恢复失败：${err.message}`, "err");
    alert("恢复默认配置失败：" + err.message);
  }
}

async function initApp() {
  try {
    const res = await fetch("/api/freesr/status");
    if (res.ok) {
      const st = await res.json();
      currentFreesrSource = st.source || "8-cost-freesr-data.json";
      syncRanksFromMap(st.ranks);
      setFreesrStatus(`当前配置：${currentFreesrSource}`);
    }
  } catch (_) {
    // fallback to runAutoSimulation
  }
  await runAutoSimulation();
}

async function runAutoSimulation() {
  const btn = $("btnRunAuto");
  btn.disabled = true;
  btn.textContent = "⏳ 计算中...";
  try {
    const cfg = buildConfigFromUI();
    const report = await apiPost("/api/simulate", cfg);
    interactiveActive = false;
    renderAll(report);
    switchTab("auto");
  } catch (err) {
    alert("模拟运行失败：" + err.message);
  } finally {
    btn.disabled = false;
    btn.textContent = "▶ 运行自动模拟";
  }
}

async function startInteractiveSession() {
  try {
    const cfg = buildConfigFromUI();
    const report = await apiPost("/api/interactive/start", cfg);
    interactiveActive = true;
    renderAll(report);
    switchTab("interactive");
  } catch (err) {
    alert("启动交互排轴失败：" + err.message);
  }
}

async function performInteractiveAction(choice) {
  if (!interactiveActive) return;
  try {
    const report = await apiPost("/api/interactive/act", { choice });
    renderAll(report);
  } catch (err) {
    alert("操作失败：" + err.message);
  }
}

async function castInteractiveUlt(char_id) {
  if (!interactiveActive) return;
  try {
    const target_ally = char_id === "1512" ? $("cfgRobinsTarget").value : null;
    const report = await apiPost("/api/interactive/ult", { char_id, target_ally });
    renderAll(report);
  } catch (err) {
    alert("终结技插队失败：" + err.message);
  }
}

async function undoInteractive() {
  if (!interactiveActive) return;
  try {
    const report = await apiPost("/api/interactive/undo", {});
    renderAll(report);
  } catch (err) {
    alert("撤销失败：" + err.message);
  }
}

async function autoRestInteractive() {
  if (!interactiveActive) return;
  try {
    const report = await apiPost("/api/interactive/auto-rest", {});
    renderAll(report);
  } catch (err) {
    alert("自动跑完失败：" + err.message);
  }
}

function bindEvents() {
  document.querySelectorAll(".tab-btn").forEach((b) => {
    b.addEventListener("click", () => switchTab(b.dataset.tab));
  });

  $("btnRunAuto").addEventListener("click", runAutoSimulation);
  $("btnStartInteractive").addEventListener("click", startInteractiveSession);
  $("btnActBasic").addEventListener("click", () => performInteractiveAction("Basic"));
  $("btnActSkill").addEventListener("click", () => performInteractiveAction("Skill"));
  $("btnUndo").addEventListener("click", undoInteractive);
  $("btnAutoRest").addEventListener("click", autoRestInteractive);

  // freesr-data.json import (file picker + drag & drop + reset)
  const fileInput = $("freesrFileInput");
  const dropzone = $("freesrDropzone");
  const triggerFilePick = () => {
    if (fileInput) {
      fileInput.value = "";
      fileInput.click();
    }
  };
  if ($("btnImportQuick")) $("btnImportQuick").addEventListener("click", triggerFilePick);
  if ($("btnImportInPanels")) $("btnImportInPanels").addEventListener("click", triggerFilePick);
  if ($("btnResetFreesr")) $("btnResetFreesr").addEventListener("click", resetFreesrToDisk);
  if (fileInput) {
    fileInput.addEventListener("change", (e) => {
      const f = e.target.files && e.target.files[0];
      if (f) importFreesrFile(f);
    });
  }
  if (dropzone) {
    dropzone.addEventListener("click", triggerFilePick);
    dropzone.addEventListener("keydown", (e) => {
      if (e.key === "Enter" || e.key === " ") {
        e.preventDefault();
        triggerFilePick();
      }
    });
    dropzone.addEventListener("dragover", (e) => {
      e.preventDefault();
      dropzone.classList.add("dragover");
    });
    dropzone.addEventListener("dragleave", () => dropzone.classList.remove("dragover"));
    dropzone.addEventListener("drop", (e) => {
      e.preventDefault();
      dropzone.classList.remove("dragover");
      const f = e.dataTransfer && e.dataTransfer.files && e.dataTransfer.files[0];
      if (f) importFreesrFile(f);
    });
  }

  if ($("cfgEnemyPreset")) {
    $("cfgEnemyPreset").addEventListener("change", () => {
      const preset = $("cfgEnemyPreset").value;
      if (preset === "Dummy") {
        $("cfgToughness").value = "300";
        $("cfgEnemySpeed").value = "0";
        $("cfgAllWeakness").checked = true;
      } else {
        $("cfgToughness").value = "30";
        $("cfgEnemySpeed").value = "204.6";
        $("cfgAllWeakness").checked = false;
      }
    });
  }

  $("logActorFilter").addEventListener("change", () => {
    if (currentReport) renderLogTable(currentReport, $("logTableBody"), true);
  });
  $("logDmgOnly").addEventListener("change", () => {
    if (currentReport) renderLogTable(currentReport, $("logTableBody"), true);
  });
  $("cfgRobinsTarget").addEventListener("change", () => {
    if (currentReport) renderInteractive(currentReport);
  });

  $("modalClose").addEventListener("click", () => $("breakdownModal").classList.add("hidden"));
  $("breakdownModal").addEventListener("click", (e) => {
    if (e.target === $("breakdownModal")) $("breakdownModal").classList.add("hidden");
  });

  window.addEventListener("keydown", (e) => {
    if (e.key === "Escape") {
      $("breakdownModal").classList.add("hidden");
      return;
    }
    if (activeTab !== "interactive" || !interactiveActive) return;
    if (["INPUT", "SELECT", "TEXTAREA"].includes(document.activeElement?.tagName)) return;

    const k = e.key.toLowerCase();
    if (k === "q" && !$("btnActBasic").disabled) {
      e.preventDefault();
      performInteractiveAction("Basic");
    } else if (k === "e" && !$("btnActSkill").disabled) {
      e.preventDefault();
      performInteractiveAction("Skill");
    } else if (["1", "2", "3", "4"].includes(k) && currentReport) {
      const c = currentReport.characters[Number(k) - 1];
      if (c && c.ult_ready && !currentReport.finished) {
        e.preventDefault();
        castInteractiveUlt(c.char_id);
      }
    } else if ((e.ctrlKey || e.metaKey) && k === "z" && !$("btnUndo").disabled) {
      e.preventDefault();
      undoInteractive();
    }
  });
}

window.addEventListener("DOMContentLoaded", () => {
  bindEvents();
  initApp();
});
