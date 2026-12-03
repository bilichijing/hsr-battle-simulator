---
name: aha-record-upload
description: >-
  Build, validate, and upload verified HSR battle simulator records to AhaNet
  (https://aha-website.win/api/v1/records) with attached FreeSR configs, canonical
  site metadata, AI-simulation disclosures, and safe AHA_UPLOAD_KEY handling.
  Use when the user asks to upload simulator records/rotations to 阿哈网 / AhaNet.
---

# AhaNet AI Record Upload Workflow

## 1. Reference Sources
- API contract: `D:\CODE\hsr-battle-simulator\record-upload-api.md`
- Reusable uploader script: `D:\CODE\hsr-battle-simulator\scripts\upload_aha_records.ps1`
- Canonical site catalogs (when local repo is available):
  - `D:\CODE\aha-website\server\modules\game-data\game-data\characters.ts` & `lightcones.ts`
  - `D:\CODE\aha-website\shared\character-affix-presets.ts` & `relic-set-data.ts`
  - `D:\CODE\aha-website\client\src\utils\weakness-config.ts`

## 2. Pre-Upload Verification & Canonical Schema Guardrails
1. **Verify exact CPU-replayed damage**: Run `gpu-beam --beam 4096 --rollouts 32768` (passing `--policy-from-summary` when a tuned summary exists, and `--qpq <id>` for QPQ configs) or `replay --summary` to generate a fresh `SimReport` JSON for every preset being uploaded. Confirm GPU-CPU parity `< 1e-6`.
2. **Exact Canonical Strings (Common Traps)**:
   - **Character names**: `艾莲` (`毁灭`), `耀嘉音` (`同谐`), **`知更鸟·晴歌`** (`记忆` — MUST use middle dot **`·` U+00B7**, NOT `•` U+2022!), `藿藿` (`丰饶`).
   - **Weakness keys**: All-weakness array is `["physical", "fire", "thunder", "ice", "wind", "quantum", "imaginary"]` — use **`"thunder"`**, NOT `"lightning"`.
   - **Environment / Target / RelicCount**: `"无交互"`, `"对单"`/`"对三"`, `"40"` (matching actual optimization cap).
3. **Affix & Relic Set Fields**:
   - Compute `validAffixCount`, `selectedAffixes`, and `affixBreakdown` using `CHARACTER_AFFIX_PRESETS` (unless the user explicitly asks for full-budget counts):
     - `1514` (艾莲): `["攻击力%", "暴击率", "暴击伤害", "速度"]`
     - `1515` (耀嘉音): `["攻击力%", "速度"]`
     - `1512` (知更鸟·晴歌): `["速度", "生命值%"]`
     - `1217` (藿藿): `["生命值%", "速度"]`
   - Populate `relicSets`, `relicSetDetails`, `outerMainSetId`, `outerSubSetId`, and `innerSetId` directly from the attached `freesr-data/*.json` using `RELIC_SET_MAP` — never hand-type set names in `remark` without cross-checking the parsed `relicSets`!
4. **Gold Cost Fields**:
   - `POST /api/v1/records` trusts caller-supplied `goldCount`, `hiddenGold`, and `permanentGold`. Compute via `src/gold.rs` (including local Astra Yao `1515` free-base rule) and explicitly disclose the rule in `remark`.
5. **Mandatory `freesrSource` & `remark` Disclosures**:
   - Attach `freesrSource: { fileName, content }` with `content` compacted via `json.dumps(..., separators=(",", ":"))` (`< 5 MiB`), matching the exact simulated `freesr-data/*.json`.
   - `remark` MUST state: (a) damage is from AI rotation simulation (`hsr-battle-simulator`, game version `4.7.54`, GPU-CPU replay parity); (b) attached FreeSR JSON is AI-generated and identical to the simulated build; (c) key assumptions (300 AV, Lv95 dummy, 300 toughness, gold rule, QPQ procs/RNG or 0-RNG); (d) distilled player-input rotation if requested.

## 3. Safe Upload Execution (`AHA_UPLOAD_KEY`)
- **Never** ask the user to paste `AHA_UPLOAD_KEY` in chat, and **never** print, log, or commit the key.
- Check key presence safely without printing it (`[string]::IsNullOrWhiteSpace(...)`); `scripts/upload_aha_records.ps1` checks `Process` → `User` → `Machine` env vars and falls back to `Read-Host -AsSecureString` when run interactively.
- Execute the final `POST` script (`powershell -ExecutionPolicy Bypass -File D:\CODE\hsr-battle-simulator\scripts\upload_aha_records.ps1 -NonInteractive`) with `BypassSandbox: true` ONLY for the network upload step (keep payload generation and validation inside the sandbox).
- On `429`, wait `Retry-After` seconds and retry at most once. On timeout/`5xx`, ask the user to check 「我的战绩」 before retrying to avoid duplicate records.
- Report every returned `201` UUID and `https://aha-website.win/record/{id}` link in a summary table.
