# Web 审查修复交接与执行计划

> For agentic workers: use superpowers:executing-plans task by task.

**Goal** 按独立审核的 H1–4、M1–6、L1–5、B1–4 修复进度、判分、操作和公平性。
**Architecture** Rust 负责资格、计时和结算，WASM 上报统一结果，浏览器负责串行写入及页面操作。每项先失败再通过，独立提交，分段重建。
**Tech Stack** Rust、wasm32、原生 JS、Node、Playwright。
**Spec** /tmp/clinic-codex-astra63-audit/REPORT.md 与 docs/continuous-audit-log.md 审查摘要。

## Global Constraints

仅 /home/krvy/.cache/clinic-standby-interrupt，分支 fix/interrupt-standby-on-return。9b62bed 是基线，较审查版 66b36a5 仅日志变化，原引擎 109a8ac。禁止推送、合并、发布与真实存档。只用合成局和临时 Chromium。任一额度剩余低于 10% 或收到停止通知即停止新增修复，落盘交接。开始时五小时 52%，周 61%。
当前 HEAD 由 git log -1 --oneline 精确获取，工作区用 git status --short 检查，原有未跟踪 legacy/node_modules/ 不提交。起点 9b62bed，尚无修复，先做 H1。每个检查点的记录提交就是该时点 HEAD，修复哈希另列。/tmp/clinic-repair63 保存本轮日志。

## Review Focus

并发首存和设置写入不能回滚。换科、手动选关不带错人。续诊及奖励重载前后一致。回床优先及等时先死亡保持。主动与被动策略、单人和三人边界分开验证。

复现原始证据请按 /tmp/clinic-codex-astra63-audit/REPRODUCE.md 第 1 节另建临时目录，运行 node 名称.cjs，对照原 logs/名称.log。原脚本含旧行为断言，修复后用项目回归判断。执行每项均先按下表入口增加失败断言，再修复、复测，提交后在持续日志和本交接追加证据。最终运行 cargo test --manifest-path engine/Cargo.toml、构建脚本、数据校验和 tests/*.cjs 全部脚本，比较实际内嵌 WASM。

### Task 1: H1
- [x] 复现 node ui.cjs，针对 browser.js 增加失败用例。旧页查体将 534 写回 490。以最后读写原文核对版本，串行写入，验证首次、设置、冲突回滚。
- [x] 修复后运行 Node 或 Chromium 对应脚本，预期 0 失败。独立提交 H1，更新日志与交接。

### Task 2: H2
- [x] 复现 node ui.cjs，针对 screens.js bridge.js 增加失败用例。闯关接班 0 人。仅相邻同科同难度使用 next，验证保留 1 人及换科。
- [x] 修复后运行 Node 或 Chromium 对应脚本，预期 0 失败。独立提交 H2，更新日志与交接。

### Task 3: H3
- [x] 复现 node probes.cjs，针对 clinical.rs shift.rs 增加失败用例。延时 1035 开留观被立即交班。登记续诊，到 1095 有结果，重载一致。
- [x] 修复后运行 cargo test --manifest-path engine/Cargo.toml --lib，预期 0 失败。独立提交 H3，更新日志与交接。

### Task 4: H4
- [x] 复现 node more-ui.cjs / node probes.cjs，针对 clinical.rs 增加失败用例。改错再改正后 1→3 次奖励。保留首次信用，复发可补救，不重复记奖。
- [x] 修复后运行 cargo test --manifest-path engine/Cargo.toml --lib，预期 0 失败。独立提交 H4，更新日志与交接。

### Task 5: M1
- [x] 复现 node probes.cjs，针对 shift.rs clinical.rs 增加失败用例。08:40 空床被后到者抢。释放时回床优先再普通，保留加班规则。
- [x] 修复后运行 cargo test --manifest-path engine/Cargo.toml --lib，预期 0 失败。独立提交 M1，更新日志与交接。

### Task 6: M2
- [x] 复现 node probes.cjs，针对 shift.rs 增加失败用例。18:00 未稳仍 93。罚分后同步评级为 83，验证立即交班及续诊。
- [x] 修复后运行 cargo test --manifest-path engine/Cargo.toml --lib，预期 0 失败。独立提交 M2，更新日志与交接。

### Task 7: M3
- [x] 复现 node more-ui.cjs，针对 web.rs bridge.js 增加失败用例。开启提示高亮 0。玩法设置刷新选项和分数，测试开关及折扣。
- [x] 修复后运行 cargo test --manifest-path engine/Cargo.toml --lib，预期 0 失败。独立提交 M3，更新日志与交接。

### Task 8: M4
- [x] 复现 node catalog.cjs，针对 presentation.js bridge.js 增加失败用例。图鉴缺转介、留观。按路径列前置和替代动作，验证无药监护及专科例外。
- [x] 修复后运行 Node 或 Chromium 对应脚本，预期 0 失败。独立提交 M4，更新日志与交接。

### Task 9: M5
- [x] 复现 node probes.cjs，针对 clinical.rs doctor.rs 增加失败用例。多余 5 项同为 144。按新增项计费，验证差额 15 和无重复扣费。
- [x] 修复后运行 cargo test --manifest-path engine/Cargo.toml --lib，预期 0 失败。独立提交 M5，更新日志与交接。

### Task 10: M6
- [x] 复现 node more-ui.cjs，针对 browser.js bridge.js 增加失败用例。拒读关窗后空白。可重试且不写未知档。
- [x] 修复后运行 Node 或 Chromium 对应脚本，预期 0 失败。独立提交 M6，更新日志与交接。

### Task 11: L1
- [x] 复现 node ui.cjs，针对 dialogs.js 增加失败用例。病房可再入院和锁床可腾。过滤无效操作，留合法出院。
- [x] 修复后运行 Node 或 Chromium 对应脚本，预期 0 失败。独立提交 L1，更新日志与交接。

### Task 12: L2
- [x] 复现 node ui.cjs，针对 game-ui.js 增加失败用例。右移后 Enter 仍精神科。确认焦点科室并检查鼠标。
- [x] 修复后运行 Node 或 Chromium 对应脚本，预期 0 失败。独立提交 L2，更新日志与交接。

### Task 13: L3
- [x] 复现 node ui.cjs / node probes.cjs，针对 dialogs.js screens.js 增加失败用例。留观多选零分与教程权重冲突。提交前说明和按科室模式生成教程。
- [x] 修复后运行 Node 或 Chromium 对应脚本，预期 0 失败。独立提交 L3，更新日志与交接。

### Task 14: L4
- [x] 复现 node ui.cjs，针对 i18n.js 增加失败用例。英语仍显示中文下一步。准确标注覆盖范围。
- [x] 修复后运行 Node 或 Chromium 对应脚本，预期 0 失败。独立提交 L4，更新日志与交接。

### Task 15: L5
- [x] 复现 node probes.cjs，针对 shift.rs 增加失败用例。1 分钟交班恢复。按满 5 分钟计，验证中断与读档。
- [x] 修复后运行 cargo test --manifest-path engine/Cargo.toml --lib，预期 0 失败。独立提交 L5，更新日志与交接。

### Task 16: B1
- [x] 复现 node pairs.cjs，针对 clinical.rs 增加失败用例。11 科 880 条无双稳。限定地狱普通双人有效模块条件，测试 55 分钟、既有 +25 与单人边界。
- [x] 修复后运行 cargo test --manifest-path engine/Cargo.toml --lib，预期 0 失败。独立提交 B1，更新日志与交接。

### Task 17: B2
- [x] 复现 node probes.cjs / node balance.cjs / node active-aware.cjs，针对 shift.rs 增加失败用例。种子 23451 零处置全三星。区分晋级与星级，主动、被动和死亡对照。
- [x] 修复后运行 cargo test --manifest-path engine/Cargo.toml --lib，预期 0 失败。独立提交 B2，更新日志与交接。

### Task 18: B3
- [x] 复现 node catalog.cjs，针对 options.rs database/*/cases.json 增加失败用例。转介首项 488/491 命中及 6 例重复。按患者稳定排列并验证唯一性。
- [x] 修复后运行 cargo test --manifest-path engine/Cargo.toml --lib，预期 0 失败。独立提交 B3，更新日志与交接。

### Task 19: B4
- [x] 复现 node probes.cjs / node active-aware.cjs，针对 clinical.rs doctor.rs shift.rs 增加失败用例。重复诊断提状态，提前离岗查体五轮赚 100。约束重复正收益并检查正常留存、技能购买。
- [x] 修复后运行 cargo test --manifest-path engine/Cargo.toml --lib，预期 0 失败。独立提交 B4，更新日志与交接。
## 检查点

未勾选为待办。Rust 文件均位于 engine/src/。中途若修改 Rust 而未记录重建，须 python3 engine/build.py 后再测页面。

### C-H1 · 5be104a

拦截旧页覆盖存档。普通写入原先只核对迁移备份，实测并发首存两次均成功。现在逐次比对原文，Web Locks 串行化，冲突回滚提示刷新。无锁环境仍做内容比对，极端同时写存在竞态。修正测试等待动作名后，cardiology-smoke.cjs 首存、设置、迁移二次写入和 Chromium 并发及旧页查体均红转绿。 验证 node tests/repair-browser.cjs 通过。

### C-H2 · 9f53a4c

保留正常下一关的留观接班。闯关原来走 start，实测 0 人。交班显式传递意图，仅相邻同难度同科室使用 next，手选关卡重置意图。真实闯关及无尽均保留 1 人，手选、闯关换科均 0。 验证 node tests/repair-browser.cjs 通过。

### C-H3 · 7ccc1f4

登记延时接诊中新开的留观。原本只在加载时补登记，1035 分钟提前交班。提交即注册并在清空前复核，直接和重载均 1095 分钟结算 1 次。Rust 全量通过。 验证 cargo test --locked --manifest-path engine/Cargo.toml --lib new_ward_order 通过。

### C-H4 · c0693c4

阻止改诊断后重复领取留观奖励。原判定读取可变诊断，实测重载后能重复监护。改用已持久化的完成结果与当前稳定状态，改诊断仍独立判分，真实复发清结果并沿用历史信用。重复设备与方案均被拒，金币、治疗数及连击不增，Rust 全量通过。 验证 cargo test --locked --manifest-path engine/Cargo.toml --lib changing_diagnosis_does_not_reopen 通过。

### C-M1 · c90b16e

释放床位后及时安置普通候诊者。原入口仅有回床者才触发。现按已有资格统一分床，回床优先。出院、转科、收治后等待 0 分钟即入 op-01，保留满床计时和延时限制，Rust 全量通过。 验证 cargo test --locked --manifest-path engine/Cargo.toml --lib ordinary_queue_claims 通过。

### C-M2 · 86819d0

抢救加班封顶时立即计入未稳处罚。原来评级刷新早于罚记，93 和 1093 未扣分。登记后同步重算，续诊与立即交班均 83 和 1083，Rust 全量通过。 验证 cargo test --locked --manifest-path engine/Cargo.toml --lib normal_overtime_caps 通过。

### C-M3 · 93ee6ad

同步临床提示选项与折扣。原设置仅回传偏好，实测即时高亮 0。首次修正后页面仍 0，发现患者视图持有旧选项。引擎切换提示时回传选项和分数，刷新患者视图，关闭保留已用。Rust 235 项与实际 WASM 开启 1 关闭 0 通过，统一重建到 M3。 验证 node tests/repair-browser.cjs 通过。

### C-M4 · 43e784b

补全图鉴的转介和留观阶段。原先只拼药械，card_flutter_cti_01 复现漏转介。按当前 491 个专科路线显示确诊与必要监护，精神科直接转介和药械替代分列，留观列检查及结算步骤。逐例检查转介标签和留观阶段。 验证 node tests/catalog-treatment-feedback.cjs 通过。

### C-M5 · f194eec

按新增多余仪器扣费。监护分支提前返回导致 5 项额外选择余额仍为 115。复用每项 3 金币规则，重复确认不再扣，转介后 129，Rust 全量通过。 验证 cargo test --locked --manifest-path engine/Cargo.toml --lib monitoring_only_charges 通过。

### C-M6 · 56a804c

为读取失败保留重试入口。无快照时原本关窗白屏，现在显示持续可见的加载失败页。Chromium 拒读后恢复权限重试成功，两次核对磁盘均未改变。 验证 node tests/repair-browser.cjs 通过。

### C-L1 · 8b7fc47

按床位资格显示操作。原腾床列表过滤手术却遗漏留观，实测 5 项。统一筛选与提交条件，6 床有两张锁床时仅显示 4 项，已住院患者只显示转科及取消。 验证 node tests/repair-browser.cjs 通过。

### C-L2 · 30faf3c

让键盘确认当前科室。原右移到肝胆内科后 Enter 仍进精神科。方向键同步选择，Tab 聚焦后 Enter 也激活当前项，保留鼠标切换测试。 验证 node tests/repair-browser.cjs 通过。

### C-L3 · d4a5367

说明留观单选规则和实际教程分权。原说明允许多选但药物得零分，保留可选错误的机制并提前提示。教程按科室列查体 10 分，按模式列失败线。浏览器分别复现后通过。 验证 node tests/repair-browser.cjs 通过。

### C-L4 · 1bdd6f6

修正英语选关导航和覆盖承诺。英语下实测下一步仍为中文，现为 Next，返回和开始同步翻译。中英文设置均注明部分翻译，病例与其他界面仍有中文。 验证 node tests/repair-browser.cjs 通过。

### C-L5 · c6fb78c

按实际累计等待时间恢复。原来收班前 1 分钟会额外恢复。首次全量 236 过 1 失败，测试 advance(3) 会向上取整为 5 分钟，改用真实到达事件断言时钟。班内保存余数，新班清零。1 分钟收班不恢复，中断后重载再等 3 加 1 才恢复，Rust 全量通过。 验证 cargo test --locked --manifest-path engine/Cargo.toml --lib rest_requires_five 通过。

### C-B1 · 396e1f5

给地狱常规双危重留出可达路径。两名非精神科无捷径、无需复核、仅两名可操作危重且首人 +10 有效模块仍在时，第二人首次合格模块给总计 +20。最早第 55 分钟提交余 5 分钟，保持等时死亡。首人、单人、困难普通组合及三人仍 +10，强制复核 +25 不变。Rust 238 项，重建后 replay/pairs.cjs 11 科各 12/80 双稳，合计 0 到 132。 验证 cargo test --locked --manifest-path engine/Cargo.toml --lib rescue_extension_tests 通过。

### C-B2 · d448249

区分通关和星级。种子 23451 八班纯等待原全三星，改后均零星且分数与解锁不变。至少正确治疗 1 人，二星覆盖新患者四分之一，三星至少一半且零死亡，沿用分数线。提前离岗空班星级测试按新规则更新。Rust 239 项，已重建，主动策略结果另记。 验证 cargo test --locked --manifest-path engine/Cargo.toml --lib stars_require 通过。

### C-B3 · f0b26be

稳定打乱转介和精神科仪器并替换六个同科同名干扰项。原固定顺序泄露，按既有患者种子分流洗牌，保留提示标记。实包非精神科首项正确 488/491 降至 186/491，精神科仪器完整正确前缀 18/18 降至 0/18，显示重名 0。数据 1082 和 66486 组合、Rust 240 项通过。B2 主动 128 班交班 127，三星 109，原 33079 仍失败，见 replay/logs/B2-active。 验证 cargo test --locked --manifest-path engine/Cargo.toml --lib referrals_and_devices_do 通过。

### C-B4 · 3b2987e

限制重复诊断和中途重开的查体收益。诊断五次压力原降至 0，现仅首次正确有正收益，重交仍耗时，误诊处罚不变。零正确治疗且未正常交班时跨重开记住已领查体次数，保留余额和技能，五轮 100 降至 20，正常交班后恢复。原按次奖励测试调整为首次奖励。技能价格不变，长期经济未校准。Rust 242 项、引擎已重建。 验证 cargo test --locked --manifest-path engine/Cargo.toml --lib early_retry_cannot_loop 通过。

## 集成验证检查点 · 39e01a2

19 项代码修复均已本地提交，最后一项 3b2987e，之后 39e01a2 记录交接。上述原始起点、计划与历史记录按时间保留。当前无未提交源文件。测试会在 legacy/test-results/ 生成临时输出。本轮仅使用合成存档，未操作玩家资料、远端和部署。额度最近读取五小时 13%、周 55%，低于 10% 只交接。

- 运行 NODE_PATH="$PWD/legacy/node_modules" CARGO_TARGET_DIR=/tmp/clinic-repair63/target CARGO_NET_OFFLINE=true out=/tmp/clinic-repair63/final bash /tmp/clinic-repair63/regress.sh。脚本追加结果，重跑请改用新 out 目录并先 mkdir。Rust 242 通过，生成物解压逐字节一致，engine.js SHA256 ec5d196b9d97e6009562c37b1109f9895b54030a48d1f2b76177ddbea883cc8d，WASM 9e839c78cabf54fc0311001c06a2417c3f6e450b7f19f576eb2c9f3aa5a7c18d。待核对 final/result 的 29 项退出码和浏览器日志，确认后追加终验。
- 独立复审范围为 9b62bed..39e01a2 的生产代码差异。单次只读输出截断约 794 token，未独立重跑。未确认新增回归，仍有 H1 无 Web Locks 环境同时写入竞争。设计取舍为 B1 仅受限双人补时，B2 覆盖率门槛为初次校准，B4 仅限制零治疗中断重开刷查体及重复正确诊断，不阻止有治疗的短局赚取其他收入。未改技能定价、全局留存或正常交班解锁。英文仍部分翻译。未实测线上、实体移动设备、多周真实学习曲线。其他未编号设计与工程建议未纳入本轮，如无尽交班重载入口、提前结束时在途检查、加班不可操作按钮、CI 重建比对和发布范围。
- 失败证据见 /tmp/clinic-repair63/*-red、L5-rounded-test-failure 和各项记录。H1 用例等待动作名曾校正，M3 首次前端未刷新，L5 首次测试受取整干扰。B2 空班及 B4 重复奖励旧预期因设计改变同步更新，保留原分数与误诊代价断言。B1 和 B2 矩阵为各项提交重建时结果，后续版本请用 replay/ 下对应脚本重放。

## 最终交接 · 用户要求停止

五小时额度最后读数 11%，周额度 55%。立即停止新修复、审查和后续测试。工作树 /home/krvy/.cache/clinic-standby-interrupt，分支 fix/interrupt-standby-on-return。基线 9b62bed，最后代码和生成物 3b2987e，文档检查点 bc7a1cb，最终 HEAD 为本节所在文档提交，可用 git log -1 --oneline 获取。19 项均已实施并通过各项针对性回归，详情见以上逐项记录。未推送、合并或发布。未接触真实存档。

|编号|代码提交|完成内容|
|---|---|---|
|H1|5be104a|拦截旧页覆盖存档|
|H2|9f53a4c|保留正常下一关的留观接班|
|H3|7ccc1f4|登记延时接诊中新开的留观|
|H4|c0693c4|阻止改诊断后重复领取留观奖励|
|M1|c90b16e|释放床位后及时安置普通候诊者|
|M2|86819d0|抢救加班封顶时立即计入未稳处罚|
|M3|93ee6ad|同步临床提示选项与折扣|
|M4|43e784b|补全图鉴的转介和留观阶段|
|M5|f194eec|按新增多余仪器扣费|
|M6|56a804c|为读取失败保留重试入口|
|L1|8b7fc47|按床位资格显示操作|
|L2|30faf3c|让键盘确认当前科室|
|L3|d4a5367|说明留观单选规则和实际教程分权|
|L4|1bdd6f6|修正英语选关导航和覆盖承诺|
|L5|c6fb78c|按实际累计等待时间恢复|
|B1|396e1f5|给地狱常规双危重留出可达路径|
|B2|d448249|区分通关和星级|
|B3|f0b26be|稳定打乱转介和精神科仪器并替换六个同科同名干扰项|
|B4|3b2987e|限制重复诊断和中途重开的查体收益|

### 当前构建与未完项

- 实包 engine.js SHA256 ec5d196b9d97e6009562c37b1109f9895b54030a48d1f2b76177ddbea883cc8d，解压 WASM 9e839c78cabf54fc0311001c06a2417c3f6e450b7f19f576eb2c9f3aa5a7c18d，与本机构建相同。
- 截止交接 /tmp/clinic-repair63/final/result 已确认通过 27/29 项，含 Rust 242 测试。通过项目为 alternate-feedback-matrix.cjs, cardiology-smoke.cjs, cargo, catalog-treatment-feedback.cjs, clinical-feedback.cjs, feedback-coverage-wasm.cjs, lab-guide.cjs, legacy-check, legacy-ui, legacy-unit, medication-wasm.cjs, medication.cjs, ordinary-consult.cjs, ordinary-feedback-matrix.cjs, overtime-standby-browser.cjs, patient-status-browser.cjs, patient-status.cjs, playtest-wasm.cjs, repair-browser.cjs, rescue-extension-browser.cjs, rescue-extension-wasm.cjs, shift-review-return-browser.cjs, shift-review-return.cjs, syntax, timing-wasm.cjs, treatment-routes.cjs, validate。
- 已返回非零退出码的终验项目为 无。无最终退出码的项目为 tutorial.cjs, web.cjs。停止时已启动的脚本可能仍在写日志，未开始或未取得退出码都不能视为通过。原始失败与修正见逐项记录，保留日志。
- 无未提交源代码。未跟踪目录 legacy/node_modules/ 为原有依赖，legacy/test-results/ 为隔离测试输出，两者均原样保留。只提交两份文档。
- Dot 接手后先核对 git status --short、git log -1 和上述 result。获准继续后在 Web 根目录只补跑下列缺失或失败项目，检查退出码和日志，再更新审计记录。不要将本轮视为已完整验收。

    NODE_PATH="$PWD/legacy/node_modules" node tests/tutorial.cjs

    NODE_PATH="$PWD/legacy/node_modules" node tests/web.cjs

关键限制包括无 Web Locks 时的极端竞态、英语部分翻译、B1 未覆盖任意三危重、B2 星级门槛与 B4 跨局收入尚未真人长期校准。B2 主动策略 127/128 交班，109 三星。独立差异复审存在输出截断，未独立复跑。分阶段探针未在最后生成物上全数重跑。技能定价及未编号建议见交接文件上一节。

## Dot 接手完成的最终验收 · 2026-12-27

原交接 a5d0c1d，19 项生产修复保持不变。两项未确认浏览器测试中 `web.cjs` 通过，`tutorial.cjs` 初次失败：H1 的异步存储锁导致测试未等入院动作完成，重复点击已经不再高亮的旧按钮。实际 trace 验证点击前后槽位和教学目标切换正常；修复测试等待 `sequence` 并断言入院床位，完整教程二次通过。全量 Rust 复跑发现 B3 打乱仪器顺序后两条旧测试仍固定取索引 1；改按 `correctDeviceIds` 真正选取错误候选，保留评分断言。242/242 全量及各 64 次重复共 128/128 通过。JS 语法并行进程首次被系统杀死，单独复验全部通过。最终 29/29 集成项目通过，9/9 当前浏览器套件通过，数据 1082/66486，4,328 病例路径零异常；实际 WASM 字节一致。最终生成物未变。

独立复验 B1–B3：11 科 880 轨迹 132 双稳；八班无治疗全零星仍通关；128 班主动策略 127 交班/109 三星；非精神科正解位于首项 186/491、精神科仪器正解前缀 0/18、同科显示重复 0。已知呼吸科地狱种子 33079 主动策略仍有 3 死亡失败，未保证所有策略或三危重可救；其它长期、兼容、英语限制见原节。

完整新增修复与证据已追加 `docs/continuous-audit-log.md` 的 D-01、D-02 以及最终验证。原始失败保留 `/tmp/clinic-dot-handoff/final/result`，综合最终退出码 `/tmp/clinic-dot-handoff/verified-result`，独立探针 `/tmp/clinic-dot-handoff/replay/logs`。当前 HEAD 为本追加所在的本地提交；未推送或部署。
