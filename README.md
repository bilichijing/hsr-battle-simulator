# 崩坏：星穹铁道 战斗模拟器 (HSR 4.7.55)

基于 **Rust 核心引擎 + 原生 OpenCL 3.0 GPU 排轴加速（双精度 `fp64`）+ 自研 FiLM-ResMLP 神经网络搜轴（PyTorch CUDA 训练 + OpenCL 融合推理）+ 原生 JavaScript 交互前端 + Python 数据提取与验证工具** 的《崩坏：星穹铁道》战斗模拟器，面向 **4.7.55** 版本并完整实现以下 4 人队伍的 300 行动值（AV）无交互木桩模拟与配装/排轴优化：

- **艾莲 (`1514`)** — 毁灭 / 冰 · 支持专武《雨天请勿排班》S1 及黑塔商店《记一位星神的陨落 (`24000`)》S5（支持 E0~E6 完整星魂与零号连线）
- **耀嘉音 (`1515`)** — 同谐 / 量子 · 支持《闪亮如她》《舞！舞！舞！》等全部同谐光锥与零号连线
- **知更鸟•晴歌 (`1512`)** — 记忆 / 风（含忆灵「晴空乐手」与 Fever 倒计时）· 支持《你将起身歌唱》《故事的下一页》《记忆永不落幕》《焚影》等全部记忆光锥
- **藿藿 (`1217`, 加强版 `enhanced_id=1`)** — 丰饶 / 风 · 支持《直到明天的明天》《等价交换》《同一种心情》等全部丰饶光锥

配装统一读取项目 `freesr-data/` 目录下的 JSON 文件（保留完整 `battle_config` 与角色元数据），支持在 Web 界面随时拖拽/选择导入新的 `freesr-data.json`（或通过命令行 `--freesr` 指定路径）实时刷新 4 名角色的等级、突破、已解锁行迹、光锥（覆盖 4 命途全部 76 把光锥）、6 件遗器主副词条（覆盖全部 64 套遗器及任意星级/强化等级）与局外/战内面板。核心战斗逻辑与触发时序均已逐项核对 **4.7.55 客户端 `DesignData` 二进制（`ConfigAbility` / Excel `FixPoint`）及多轮实机录屏验证**。

---

## 目录结构

```text
hsr-battle-simulator/
├── Cargo.toml                            # Rust 工程配置（仅依赖 serde / serde_json，GPU 零额外 crate）
├── AGENTS.md                             # 实机对齐不变量、配装约束与工程护栏
├── freesr-data/                                                  # 统一存放配装 JSON（18 组预设，含完整 battle_config 与隐金 x-cost 前缀）
│   ├── 6-cost-optimized-24000-e0astra-freesr-data.json           # 6(8)金：星神艾莲 + 0魂耀嘉音（0 随机，实机 9551 万）
│   ├── 7-cost-optimized-24000-freesr-data.json                   # 7(9)金：星神艾莲最优 0 随机（实机 1.19 亿）
│   ├── 7-cost-optimized-e0astra-freesr-data.json                 # 7(9)金：专武艾莲 + 0魂耀嘉音（0 随机）
│   ├── 7-cost-optimized-e1robins-freesr-data.json                # 7(9)金：专武艾莲 + 1魂晴歌（0 随机）
│   ├── 8-cost-freesr-data.json                                   # 8(10)金：原始基线配装文件（只读基线）
│   ├── 8-cost-optimized-freesr-data.json                         # 8(10)金：常规专武优化配装（贪噬禁果的异端 4）
│   ├── 8-cost-optimized-23066-freesr-data.json                   # 8(10)金：专武艾莲（天才 4 + 充能绳，0 随机）
│   ├── 8-cost-optimized-24000-23063-freesr-data.json             # 8(10)金：星神艾莲 + 晴歌专武 S1（0 随机，实机 1.37 亿）
│   ├── 8-cost-optimized-24000-e2astra-freesr-data.json           # 8(10)金：星神艾莲 + 耀嘉音 2 魂（0 随机）
│   ├── 8-cost-optimized-24000-23067-freesr-data.json             # 8(10)金：星神艾莲 + 耀嘉音专武 S1（0 随机）
│   ├── 11-cost-optimized-e6-24000-freesr-data.json               # 11(13)金：6魂星神艾莲 + 焚影晴歌（0 随机，实机 2.30 亿）
│   ├── 12-cost-optimized-e6-{,noqpq-}freesr-data.json            # 12(14)金：6魂专武艾莲 DDD（等价交换 / 0 随机）
│   ├── 13-cost-optimized-e6-23067-{,noqpq-}freesr-data.json      # 13(15)金：6魂专武 + 闪亮如她 S1（等价交换 / 0 随机）
│   ├── 14-cost-optimized-e6-23067-23063-{,noqpq-}freesr-data.json # 14(16)金：6魂专武 + 闪亮如她 + 你将起身歌唱（等价交换 / 0 随机）
│   └── 15-cost-optimized-e6-e2astra-23067-23063-noqpq-freesr-data.json # 15(17)金：6魂三专 + 耀嘉音 2 魂（0 随机）
├── rotations/                                                    # 与 freesr-data/ 严格同名的 18 组最优操作流程 JSON（手操步骤 + 时间轴 + CombatOp）
├── models/
│   └── base_film_resmlp.hsrnn            # 训练好的 FiLM-ResMLP 紧凑推理权重（626K 参数 / 2.39 MiB，OpenCL 原生直接加载）
├── nn/                                   # PyTorch CUDA (RTX 4060) 神经网络定义、自举训练与微调管线
│   ├── model.py                          # FiLM-ResMLP（64 维配装 FiLM 编码 + 112 维状态编码 + 3 残差块 + Value/Policy 双头）与 .hsrnn 导出
│   ├── dataset.py                        # 零拷贝二进制轨迹分片（HSRDS001）加载与多轮回放池管理
│   ├── train.py                          # RTX 4060 BF16 混合精度训练（Expectile Value + 优势加权/标签平滑 Policy）
│   ├── self_play.py                      # 多轮 Expert Iteration 自举编排（nn-export -> train -> 导出权重循环）
│   ├── finetune.py                       # 单配装测试时微调冲榜脚本（~35 秒/配置，微调后自动跑宽束 NN 搜索）
│   └── check_parity.py                   # PyTorch <-> Rust CPU <-> OpenCL RTX 4060 三方前向数值一致性检验
├── data/
│   ├── game_data.json                    # Python 从 4.7.55 nanoka/包体提取的标准化战斗数据
│   └── nanoka/                           # 4.7.55 原始 JSON 缓存
├── src/                                  # Rust 核心模拟引擎 + GPU 引擎 + NN 融合推理 + 优化器 + HTTP 服务
│   ├── main.rs                           # CLI 入口（sim / serve / optimize / gpu-beam / gpu-bench / nn-export / nn-search / nn-bench / replay）
│   ├── lib.rs                            # 模块导出与 30 项实机/金数/配对回放/GPU/NN 回归单元测试
│   ├── nn.rs                             # 64+112 维特征编码、放宽合法掩码、CPU 参考 FiLM-ResMLP、.hsrnn 读写与 .bin 轨迹导出
│   ├── gold.rs                           # 配队原金/隐金/常驻金计算器（兼容 aha-website 规则 + 耀嘉音同吉尔伽美什）
│   ├── types.rs                          # 枚举、配置、AI 策略、伤害乘区明细、日志与确定性 PRNG
│   ├── data.rs                           # game_data.json 与 freesr-data.json 解析及局外面板计算
│   ├── stats.rs                          # 面板汇总（区分 atk_convert / hp_convert 防递归转化）
│   ├── av.rs                             # 官方 AV 行动条、变速重算、拉条/推条与自拉条结算
│   ├── buff.rs                           # Buff/光环生命周期（TurnStart/TurnEnd/Permanent）
│   ├── damage.rs                         # 全乘区伤害公式（无视防御≤100%、暴击夹紧[0,1]、击破与真伤）
│   ├── enemy.rs                          # 无交互木桩模型（数量/等级/韧性/弱点/速度可配置）
│   ├── sim.rs                            # 实机四阶段回合生命周期、忆灵白值继承、事件钩子与快照撤销
│   ├── gear.rs                           # 全光锥与遗器触发时序（含 Fever InsertAbility 后置结算）
│   ├── ai.rs                             # 自动排轴 AI（终结技插队优先级 + 战技/普攻决策）
│   ├── optimizer.rs                      # 多阶段配装坐标下降 + 时间分桶 Beam Search 优化器 + 合成配装池生成器（支持 CPU/GPU/NN）
│   ├── rotation.rs                       # 最优完整操作流程 JSON 持久化、手操步骤提炼、择优覆盖与同名配对
│   ├── gpu.rs                            # 零依赖 Windows OpenCL 3.0 运行时、PTX 缓存、NN 显存推理与 Beam/Lockstep Rollout 调度
│   ├── gpu_kernel.cl                     # 全双精度 fp64 战斗内核 + float4 向量化 FiLM-ResMLP 融合推理与零同步策略 Rollout 内核
│   ├── server.rs                         # 零外部依赖轻量 HTTP 服务（REST API + 静态前端）
│   └── characters/
│       ├── ellen.rs                      # 艾莲 4.7.54：鲨牙布、咬合力/咬痕、冰海潜游式、零号连线、A2/A4/A6、E1~E6
│       ├── astra.rs                      # 耀嘉音：非转化攻转移、A2阶梯暴伤、切分音、结界真伤→附加伤、零号连线、E1~E6
│       ├── robins.rs                     # 知更鸟•晴歌：晴空乐手、Fever/倒计时、气氛值、A2快照、特邀嘉宾白名单、E1~E6
│       └── huohuo.rs                     # 加强版藿藿：2T开局/4T刷新禳命、忆灵回合触发、A4高能增攻、A6回能、E1~E6
├── web/                                  # 原生 JavaScript 交互前端
│   ├── index.html                        # 主界面（自动模拟 / 交互排轴 / 面板与增益 / 乘区弹窗）
│   ├── styles.css                        # 深色主题样式
│   └── app.js                            # 配置管理、SVG AV 时间轴、伤害乘区弹窗与快捷键排轴
└── scripts/                              # Python / PowerShell 辅助脚本
    ├── extract_game_data.py              # 4.7.55 nanoka/包体数据抓取与标准化生成
    ├── inspect_package.py                # 游戏包体 DesignV/ConfigAbility 二进制分析脚本
    ├── run_and_verify.py                 # 自动化基准测试、守恒校验与 HTTP 端到端探针
    └── upload_aha_records.ps1            # 阿哈网成绩上传脚本（支持 -PayloadDir / -Files，环境变量读取 Key）
```

---

## 快速开始

### 1. 构建与 300 AV 命令行模拟

```powershell
# 编译 Release 版本
cargo build --release

# 运行默认 300 AV 单体 Lv95 木桩（韧性 300）模拟
.\target\release\hsr-battle-simulator.exe sim

# 指定自定义 freesr-data、3 目标木桩、覆写星魂并导出完整 JSON 报告
.\target\release\hsr-battle-simulator.exe sim --freesr freesr-data/13-cost-optimized-e6-23067-noqpq-freesr-data.json --enemies 3 --json report_3t.json
```

### 2. 本地 NVIDIA GPU（OpenCL 3.0）排轴搜索与性能基准

模拟器通过 Windows `OpenCL.dll` 动态加载本地 GPU 驱动（**无需安装 CUDA Toolkit 或额外 Rust 依赖**），在 OpenCL C 中使用完整 IEEE-754 双精度（`cl_khr_fp64`）运行全量 300 AV 战斗内核，并自动将 Top-24 GPU 候选轴送回权威 CPU `BattleSim::replay_ops` 做位级复验（实测误差 `0.000e0` ~ `1e-16`）。

```powershell
# 1. 对指定配装运行超宽 GPU Beam Search + 32,768 局并行 LNS Rollout 微调并打印完整手操轴
#    （内置多策略种子注入，裸跑也能找到深谷策略；传入 --save-rotation 时按与 freesr-data 相同文件名保存到 rotations/，同战斗条件下仅超越历史最高分才覆盖）
.\target\release\hsr-battle-simulator.exe gpu-beam `
  --freesr freesr-data/14-cost-optimized-e6-23067-23063-noqpq-freesr-data.json `
  --beam 4096 --rollouts 32768 --save-rotation

# 2. 对比 CPU Beam Search 与本地 GPU 不同束宽的耗时、吞吐与 CPU 复验伤害
.\target\release\hsr-battle-simulator.exe gpu-bench `
  --freesr freesr-data/12-cost-optimized-e6-noqpq-freesr-data.json `
  --cpu-beam 64 --gpu-beams 64,256,1024,4096 --rollouts 32768

# 3. 配装 + 排轴联合优化（开启 --gpu 使用 RTX GPU 加速；支持 --ellen-lc / --astra-lc / --robins-lc / --huohuo-lc / --rank 覆写；
#    传入 --out-freesr 时自动按隐金补上 {N}-cost- 前缀，并同步将最优完整操作流程以完全相同文件名保存到 rotations/{N}-cost-*.json）
.\target\release\hsr-battle-simulator.exe optimize --gpu --beam 512 --rollouts 16384 `
  --ellen-lc 24000:5 --rank 1514:6 --no-qpq `
  --out-freesr freesr-data/optimized-e6-24000-freesr-data.json `
  --out-summary opt_summary.json

# 4. 独立回放已保存的最优流程文件并校验 100% 可复现性（未传 --freesr 时自动匹配同名 freesr-data/*.json）
.\target\release\hsr-battle-simulator.exe replay --rotation rotations/11-cost-optimized-e6-24000-freesr-data.json
```

> **RTX 4060 Laptop GPU（24 CUs / 8 GiB VRAM）实测表现**：
> - `GPU Beam-4096` 单次搜索耗时仅约 **1.3 ~ 2.2 秒**（评估约 **400 万** 次状态转移，峰值吞吐 **180万 ~ 302万 evals/s**），比 `CPU Beam-64`（3.9 ~ 5.1 秒）更快且束宽扩大 **64 倍**。
> - `GPU Rollout-32768`（并行大邻域扰动微调）约 **0.8 ~ 1.5 秒** 跑完 32,768 场完整 300 AV 战斗（**2.1万 ~ 5.6万 局/秒**）。
> - 在 100% 实机对齐（370 速晴空乐手 + `67.35 AV` Fever 后置结算 + `73.89 → 136.28 AV` 回合开始拉条规则）下，无 QPQ E6 配置的 GPU 搜索结果达到 **`265,403,471.2`**（`884,678 DPAV`，Top-24 CPU 复验相对误差 **`0.000e0`**）。

### 3. 神经网络排轴搜索与本地 RTX 4060 训练（FiLM-ResMLP）

针对手工启发式估值在长视野（30~150 AV 延迟收益）下容易剪掉高潜拐点、以及随机扰动探索盲目两大瓶颈，本分支实现了 **Policy + Value 双头 FiLM-ResMLP 神经网络 + Expert Iteration 自举训练 + OpenCL 原生融合推理**：

- **网络结构与尺度无关设计**：
  - `TeamEncoder`（`64 → 128 → 64 → 7×256`）在开局前**仅运行一次**，将队伍面板、星魂、光锥、遗器与目标数编码为 **FiLM（特征级缩放与偏移）** 参数；单状态推理仅计算 112 维马尔可夫动态状态经 3 层 256 宽残差块的前向传播（权重 ~1.97 MB，完整驻留 RTX 4060 24 MB L2 缓存）。
  - **Value 头**采用非对称 Expectile 回归（$\tau = 0.85$）预测归一化剩余最优总伤 $(D_{\text{final}} - D(s)) / D_{\text{auto}}$，跨 6~15 金与 1~5 目标完全尺度无关。
  - **Policy 头**采用合法动作掩码 + 优势加权 + 标签平滑交叉熵训练，并在 NN 搜索中放宽非绝对劣势的手工硬剪枝（`is_op_legal_nn`），驱动 220 步零主机同步的 Lockstep 多温度策略 Rollout。
  - 推理无需 Python 环境：Rust 二进制直接加载 `models/base_film_resmlp.hsrnn` 至 OpenCL 显存运行，且所有输出轴仍经权威 CPU `BattleSim::replay_ops` 位级校验（误差 `0.000e0 ~ 2.4e-16`）。

#### 使用预训练通用权重搜轴与对比评测（零 Python 依赖）

```powershell
# 1. 使用仓库内置的通用 FiLM-ResMLP 权重进行 NN 引导搜轴（Beam + 种子/零种子双阶段策略 Rollout）
.\target\release\hsr-battle-simulator.exe nn-search `
  --freesr freesr-data/12-cost-optimized-e6-freesr-data.json `
  --nn-model models/base_film_resmlp.hsrnn `
  --beam 2048 --rollouts 16384 --save-rotation

# 2. 手工启发式 GPU Beam vs 神经网络多束宽头对头对比（支持 --enemies 3 测试多目标泛化）
.\target\release\hsr-battle-simulator.exe nn-bench `
  --freesr freesr-data/15-cost-optimized-e6-e2astra-23067-23063-noqpq-freesr-data.json `
  --nn-model models/base_film_resmlp.hsrnn `
  --beams 256,512,1024,2048 --rollouts 16384

# 3. 也支持通过可选 --nn-model 直接挂载到 gpu-beam 或 optimize（不传时完全保持原行为）
.\target\release\hsr-battle-simulator.exe gpu-beam `
  --freesr freesr-data/8-cost-optimized-freesr-data.json `
  --nn-model models/base_film_resmlp.hsrnn --beam 2048 --rollouts 16384 --save-rotation
```

#### 本地 RTX 4060 从零训练与单配装微调（Python `.venv` + PyTorch CUDA）

```powershell
# 1. 创建隔离虚拟环境并安装支持 RTX 4060 的 PyTorch CUDA（内置 CUDA 运行时，免装 nvcc）
python -m venv .venv
.\.venv\Scripts\python.exe -m pip install numpy torch --index-url https://download.pytorch.org/whl/cu126

# 2. 校验 PyTorch <-> Rust CPU <-> OpenCL RTX 4060 三方数值一致性（误差 < 2e-7）
.\.venv\Scripts\python.exe nn\check_parity.py

# 3. 启动 4 轮 Expert Iteration 自举训练（18 预设 + 48 合成扰动配装/轮，约 20~25 分钟，支持 --start-round 续训）
.\.venv\Scripts\python.exe -u nn\self_play.py --rounds 4 --synthetic 48 --beam 512 --synth-beam 256 --rollouts 2048 --epochs 32

# 4. 针对指定配装做 ~35 秒单配装微调并运行 Beam-4096 + Rollout-32768 冲榜
.\.venv\Scripts\python.exe -u nn\finetune.py `
  --freesr freesr-data/8-cost-optimized-freesr-data.json `
  --rounds 2 --export-beam 1024 --export-rollouts 4096 --final-beam 4096 --final-rollouts 32768 --save-rotation
```

> **RTX 4060 Laptop GPU（8 GiB VRAM）神经网络实测表现**：
> - **训练与精度**：4 轮自举累计 **264 组配置 / 1,462,683 条样本** 直接驻留显存，BF16 混合精度单轮 24~32 epoch 仅需 **23 ~ 64 秒**；跨配装留出验证集达到 `v_loss = 0.0027`、`MAE = 0.1087`、精英决策 **Top-1 准确率 93.0%**；三方前向误差 `< 2e-7`。
> - **推理吞吐**：8,192 局全 300 AV Lockstep NN 策略 Rollout（约 180 万次前向 + `fp64` 战斗推进）仅耗时 **1.0 ~ 1.4 秒**。
> - **搜轴收益**：在 18 套预设中直接刷新 **11 套**原 `gpu-beam 4096` 历史纪录（如 `12-cost-e6` `259.96M → 282.54M` **+8.69%**、`15-cost` `405.56M → 424.59M` **+4.69%**、`14-cost-noqpq` `354.68M → 369.17M` **+4.09%**、`8-cost-optimized` `124.58M → 126.03M` **+1.17%**）；在训练预设未收录的 **3 目标泛化测试**（`8-cost-optimized --enemies 3`）中以 `158.96M` 领先手工启发式 `150.03M`（**+893 万 / +5.95%**）。

### 4. 启动 Web 交互式排轴界面

```powershell
.\target\release\hsr-battle-simulator.exe serve --port 8765
```

浏览器打开 **http://127.0.0.1:8765** 即可使用：
- **动态导入 `freesr-data.json`**：支持拖拽/选择任意 `freesr-data.json`，实时重算角色等级、星魂、行迹、光锥、6 件遗器与面板（可选覆盖保存，支持一键恢复默认）。
- **300 AV 自动模拟**：展示总伤、DPAV、4 人伤害占比、交互式 SVG AV 时间轴，点击任意行动行或时间轴节点可展开每段伤害完整乘区公式。
- **交互式手动排轴**：支持逐回合选择普攻/战技（快捷键 `Q` / `E`）、随时插队施放 4 人终结技（快捷键 `1`~`4`）、单步撤销（`Ctrl+Z`）及“剩余 AV 自动跑完”。

### 5. 运行单元测试与端到端验证

```powershell
# 运行全部 30 项 Rust 回归测试（含全组 GPU-CPU 位级对齐、FiLM-ResMLP CPU/OpenCL 前向与搜轴对齐、星神 24000 对齐、18 组配对流程 100% 精确回放、实机 370 速、67.35 AV Fever 时序、73.89->136.28 AV 回合开始规则与金数/词条合法性校验）
cargo test --release

# PyTorch <-> Rust CPU <-> OpenCL 三方神经网络前向数值一致性校验
.\.venv\Scripts\python.exe nn\check_parity.py

# Python 基准守恒校验 + HTTP API 端到端探针
python scripts/run_and_verify.py --probe-server

# 重新生成 data/game_data.json（默认复用 data/nanoka 缓存）
python scripts/extract_game_data.py
```

---

## 已收录配装与 300 AV 单体基准一览（6 ~ 15 金）

以下 18 组配装均保存在 `freesr-data/`，并在 `rotations/` 中配对保存了 CPU 零误差复现的完整操作流程（均通过 `test_all_saved_rotations_match_freesr_and_replay_exact` 校验；标注 `NN` 的 11 组已由本分支 FiLM-ResMLP 神经网络刷新原 `gpu-beam 4096` 纪录；凡艾莲佩戴《记一位星神的陨落》S5 的模拟值均按「破韧后 +24% 增伤全程吃满」计算）：

| 金数（隐/原） | 配装文件（`freesr-data/`） | 核心阵容与光锥 | 单体 300 AV 模拟 | 动数 | 搜轴引擎 | 实机核验（205速/30韧性/物冰量弱） |
| :--- | :--- | :--- | ---: | :---: | :---: | :--- |
| **6(8)金** | `6-cost-optimized-24000-e0astra-freesr-data.json` | 艾莲E2星神 / 耀E0舞 / 晴E2记忆 / 藿E1明天（0随机） | 95,824,368.7 | 46 | **NN** | **9,551 万** *(旧轴)* |
| **7(9)金** | `7-cost-optimized-e1robins-freesr-data.json` | 艾莲E2专武 / 耀E1舞 / 晴E1下一页 / 藿E1明天（0随机） | 93,519,304.9 | 48 | GPU | — |
| **7(9)金** | `7-cost-optimized-e0astra-freesr-data.json` | 艾莲E2专武 / 耀E0舞 / 晴E2记忆 / 藿E1明天（0随机） | 102,873,735.3 | 46 | GPU | — |
| **7(9)金** | `7-cost-optimized-24000-freesr-data.json` | 艾莲E2星神 / 耀E1舞 / 晴E2下一页 / 藿E1明天（0随机） | 119,861,226.1 | 46 | GPU | **1.19 亿** |
| **8(10)金** | `8-cost-freesr-data.json` | 原始只读基线配装（艾莲E2专武 / 藿E1同一种心情） | 110,451,744.4 | 40 | **NN** | — |
| **8(10)金** | `8-cost-optimized-freesr-data.json` | 艾莲E2专武（异端4）/ 耀E1舞 / 晴E2记忆 / 藿E1明天 | 126,028,059.3 | 50 | **NN-FT** | — |
| **8(10)金** | `8-cost-optimized-23066-freesr-data.json` | 艾莲E2专武（天才4充能绳）/ 耀E1舞 / 晴E2下一页 / 藿E1明天 | 131,001,803.4 | 48 | **NN** | — |
| **8(10)金** | `8-cost-optimized-24000-23067-freesr-data.json` | 艾莲E2星神 / 耀E1**闪亮如她** / 晴E2下一页 / 藿E1明天 | 134,230,322.0 | 46 | GPU | — |
| **8(10)金** | `8-cost-optimized-24000-e2astra-freesr-data.json` | 艾莲E2星神 / 耀**E2**舞 / 晴E2下一页 / 藿E1明天 | 137,544,857.6 | 46 | **NN** | — |
| **8(10)金** | `8-cost-optimized-24000-23063-freesr-data.json` | 艾莲E2星神 / 耀E1舞 / 晴E2**你将起身歌唱** / 藿E1心情（0随机） | **141,308,789.4** | 58 | GPU | **1.37 亿** |
| **11(13)金** | `11-cost-optimized-e6-24000-freesr-data.json` | 艾莲**E6**星神 / 耀E1舞 / 晴E2**焚影** / 藿E1心情（0随机） | **238,652,070.7** | 61 | **NN** | **2.30 亿** *(旧轴)* |
| **12(14)金** | `12-cost-optimized-e6-noqpq-freesr-data.json` | 艾莲E6专武 / 耀E1舞 / 晴E2记忆 / 藿E1明天（0随机） | 265,441,988.4 | 61 | GPU | — |
| **12(14)金** | `12-cost-optimized-e6-freesr-data.json` | 艾莲E6专武 / 耀E1舞 / 晴E2下一页 / 藿E1等价交换 | **282,539,304.4** | 65 | **NN** | — |
| **13(15)金** | `13-cost-optimized-e6-23067-noqpq-freesr-data.json` | 艾莲E6专武 / 耀E1闪亮如她 / 晴E2下一页 / 藿E1明天（0随机） | 316,309,691.3 | 65 | **NN** | — |
| **13(15)金** | `13-cost-optimized-e6-23067-freesr-data.json` | 艾莲E6专武 / 耀E1闪亮如她 / 晴E2下一页 / 藿E1等价交换 | **316,952,252.4** | 67 | **NN** | — |
| **14(16)金** | `14-cost-optimized-e6-23067-23063-freesr-data.json` | 艾莲E6专武 / 耀E1闪亮如她 / 晴E2你将起身歌唱 / 藿E1等价交换 | 344,986,613.6 | 67 | GPU | — |
| **14(16)金** | `14-cost-optimized-e6-23067-23063-noqpq-freesr-data.json` | 艾莲E6专武 / 耀E1闪亮如她 / 晴E2你将起身歌唱 / 藿E1明天（0随机） | **369,174,820.7** | 67 | **NN** | — |
| **15(17)金** | `15-cost-optimized-e6-e2astra-23067-23063-noqpq-freesr-data.json` | 艾莲E6专武 / 耀**E2**闪亮如她 / 晴E2你将起身歌唱 / 藿E1明天（0随机） | **424,589,204.9** | 67 | **NN-FT** | — |

---

## 已核对的 4.7.55 关键机制与实机对齐不变量

1. **四阶段回合生命周期与官方 `ReduceActionDelay` 规则**：
   - 严格区分 **回合开始（`OnTurnStart` `05 0c`）→ 行动前插队大招 → 正常回合主行动（`in_normal_turn_action`）→ 行动后插队大招与额外回合（Extra Turn）→ 正式回合结束（`OnTurnEnd` `05 28`）**。
   - **自拉条缓冲（`ModifyActionDelayAfterTurn`）** 仅在角色执行自身正常回合主普攻/战技期间生效（如艾莲 E1 6 咬合力强普 +25%、蕃息 +20%）；在 `OnTurnStart`（如艾莲 E1 回合开始 +4 咬合力触发 A4 溢出拉条）与行动前大招期间，`current_av == 0` 直接结算且不带入下一动（实机验证：`73.89 → 136.28 AV`）。
   - 正常回合行动后未进入正式 `OnTurnEnd` 前施放的大招与额外回合，均在 `OnTurnEnd` 之前执行，不提前重置艾莲 A4 潜水拉条次数，也不消耗 `TargetTurnStart` 类 Buff（如【特邀嘉宾】）。
2. **基础伤害与充能公式**：
   - 无视防御 + 减防总和夹紧至 `100%`；暴击率夹紧至 `[0, 1]`（默认期望伤害 `1 + CR × CD`，支持强制暴击或固定种子随机暴击）。
   - 充能效率严格按包体指令区分：`b3 0e 22` 吃充能效率（含等价交换 `16×(1+ERR)`、鎏金乐章、贝茜战吼、藿藿 A2/A6 等），`b3 0e 82 02` / `86 08` 为固定回能（藿藿/晴歌大招 `20%`、晴歌 A4 `+3`）。
   - 进战秘技严格按 **`知更鸟•晴歌 (1512) → 藿藿 (1217) → 艾莲 (1514) → 耀嘉音 (1515 自动战技)`** 顺序结算。
3. **艾莲 (`1514`, v4.7.54) & 耀嘉音 (`1515`) 零号连线**：
   - **艾莲 4.7.54 星魂**：E1 为回合开始 `+4` 咬合力、6 咬合力强普自拉 `25%`、**冰抗性穿透 `+20%`**；E2 为强普后鲨牙布立刻追击、`+1` 咬合力与下一次强普 `+40%` 暴伤（无额外 `+5` 回能）；E4 为强普无视防御 **`24%`**；E6 为 **冰抗性穿透 `+20%`** 与【狂宴时刻】上限 **2 层**（无额外 +3 弹射）；零号连线 `利齿修剪法`（`Skill13`）提供 `+1` 额外咬合力与 `+1` 天赋咬合力。
   - **耀嘉音 (`1515`, v4.7.55)**：战技转攻与 A2 阶梯暴伤均排除外部转化攻击力（`atk_convert`），防止与晴歌 A2 递归叠加；常规战斗攻击的【切分音】在命中前结算（秘技进战在命中后 +1）且始终仅对普攻生效；**E2** 除战技额外 `+12%` 攻击力转化外，每层【切分音】使我方全体（含忆灵）暴伤 `+4%`（上限 `+40%`）；终结技按 4.7.55 二进制**先展开结界再造成全体量子伤害**，结界内队友普攻后先结算 E1 `24%` 真伤，再结算 `40%` 攻击力量子附加伤。
4. **知更鸟•晴歌 (`1512`) 忆灵与 Fever 实机机制**：
   - **忆灵白值继承**：【晴空乐手】白值严格继承晴歌角色+光锥白值（`spd_base = 95 × 180% = 171.0`，`hp_base = rb.base_hp × 70%`），局外面板 `%` 与缩放绿字单独继承；局内百分比加速（翁法罗斯 `+8%`、藿藿 E1 `+12%`、E4）与百分比生命（救世主 4pc `+24%`）**仅乘算忆灵白值**（实机验证：晴歌局内 `205` 速 → 晴空乐手 `370` 速 / `26.99 AV`）。
   - **Fever 插入技时序与【特邀嘉宾】白名单**：气氛值满 12 进入【Fever】为 `InsertAbility`，在触发技能的 `OnAfterUseSkill`（如舞！舞！舞！ / 闪亮如她 / 翔鹰 4pc）结算完毕后才解除 `HideAction` 上行动条（实机验证：`40.36 + 26.99 = 67.35 AV`）；持有【特邀嘉宾】的角色受 `TAvatar_RobinS_00_ActionDelayWhiteList` 限制，其舞！舞！舞！仅能拉条自身，无法拉条队友或晴空乐手。
   - **A2【偏离和弦】**：在攻击前（`OnAttack`）按当下 `hyper_value` 快照锁定数值，不随后续气氛值变化而动态刷新。
   - **加强版藿藿 (`1217`)**：A2 开局【禳命】`2` 回合，战技/终结技刷新为 `4` 回合（含 E1 `+1`）；监听全队（含忆灵「晴空乐手」）回合开始及终结技触发治疗、A6 回能与晴歌 A4【律动】刷新。
5. **关键光锥实装（CPU + GPU `fp64` 镜像对齐）**：
   - **《记一位星神的陨落 (`24000`)》**：装备者每次攻击前（`OnAttack`，排除鲨牙布 `FollowUp`）永久叠加 `+16%` 攻击力（S5，上限 4 层 `+64%`）；击破弱点后 `+24%` 增伤按研究口径在模拟中视为全程吃满（`lc24000_stacks` 同步纳入 OpenCL `GpuSimState`）。
   - **《你将起身歌唱 (`23063`)》**：面板 `+30%` 生命（S1），进战自拉条 `+30%`（与晴歌秘技 `+20%` 叠加至 50%），`SourceTurnStart` 2 回合【新声】光环为全队（含晴空乐手）提供 `+20%` 白值速度（Fever 期间不掉回合），施放终结技后回复 `+1` 战技点。
   - **《焚影 (`20021`)》**：3★ 记忆光锥，首次召唤忆灵时立即回复 `+12` 能量并产 `+1` 战技点，可支持 180 速生命绳晴歌首动直接满能开大。
