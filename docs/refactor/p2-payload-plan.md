# P2 条件性消息减量：只读现役基线及实施门禁

基线为精确 670daa91a101e1d6050e0a80e2705b8e06a4f468 的独立只读 archive。本轮没有修改 WASM、协议、存档或运行时。W2 的已验证状态拆分只改变 classic 脚本职责；实际 browser/UI 数字以此时已整合代码为准，C1/C2/T2/U/W2 合入后须用最终同一候选前后的代码与包重采，不能拿本次数字宣称新方案通过。

## 真实数据

复用原 Codex 固定随机字节21，easy 精神科 endless 第2班，初始view、start、逐次 standby_until_event 至自然交班。真实 WASM import reply 的 length 是实际UTF-8 bytes，不是重新 stringify 后的网络请求；保存长度为真实 persist UTF-8；线性容量非常驻RSS。31个独立局（3预热不计）Node26.15.1直接调用，另实际离线 Chromium160.0.8195.19 file:// 中拦截真实 reply length、20个独立host局和12个独立完整UI dispatch局（各2预热）。不同组在并行机器负载下采样，不能将host/UI p95之间的差当作优化收益。

| 时间点 | reply B | options重新编码 B | 非active options B |
|---|---:|---:|---:|
| 空档初次view | 5,696,513 | 2 | 2 |
| 开场3名 | 65,027 | 48,871 | 2 |
| 第15次等待，18名 | 332,947 | 288,820 | 224,081 |
| 第17次等待，19名交班 | 350,708 | 304,705 | 239,966 |

第15次活跃4、候诊13、离院1，options约占86.75%；非active options占整个reply的67.30%。直接Node第15次 median/p95 4.55/11.45ms，所有527次等待 p95=9.78ms；真实host第15次 median/p95 6.4/25.4ms（340次等待 p95=20.1ms），真实UI dispatch第15次 median/p95 12/17ms（204次等待 p95=13.6ms）。UI计时包含同步渲染和DOM构造，不含完整绘制/人手输入。第15次比旧报告329,923略大，主要问题仍是重复options。

## 消费者与不可删的数据

- 正式活动患者：诊断选择顺序、检查提示/时间/已开/待回、药械/风险、会诊/转介、复评/留观、手术、理由码与提示折扣保留完整，JSON/WASM患者index和UID不重排；C1/C2调整reason后按新约定。
- 非active不能当作“没有历史”。本班复盘用 p.options.exam 查完成检查的 countsAsWorkup、standardizedScale，区分推荐项、量表、额外排查和扣分表述；取消检查历史、待报告时间、既往回院收据、病例数据、有效医嘱、医生账本一律保留。formatTreatmentFeedback及visitStageLabel还使用wardPlan、reassessment、surgery、治疗阶段，不能笼统删所有非active options。返回active时下一次真实engine ack必须立即返回完整选项，不使用陈旧候诊投影。
- 完整历史病历由原病例目录、已完成检查/结果、报告与实际有效医嘱生成；局部药名改动由C/U owner确定，不丢历史局部名。图鉴用病例目录、collection/variants及P1索引，不精简这些数据；通知依赖notice_log、患者、历史报告，收据和当前治疗记录仍区分，已读状态不变。
- 初次view全目录、纯读取/锁行为不变；提示设置partial patch同样立即回传该投影下的options/评分，失败不更新。恢复合法存档、交班、失败、菜单读取不变。当前默认WASM回复仍提供完整options给现有测试和调用方。

## 优先候选及边界

仅投影非active的 exam 数组：保持其他option项完整，已完成检查所需原policy行（按真实记录ID）、pending/阶段/历史取消显示所需原policy行及必要元数据精确保留。若最终任一消费者仍要未开具非active检查菜单，保留该场景full或提供现有只读full模式。不要粗暴摘要active、历史用药或所有字段。重新active由真实engine重建菜单。

对第15次真实回复做离线JSON体积估算（未改引擎、未验证显示）：仅保留非active exam的已做/待报告项，其他字段不动，预计130,511B，降60.8%；终局估算133,811B降61.8%；开局不变。估算只决定值得尝试，不证明语义或CPU收益；最终须检查真实pending数据结构、取消历史而非照抄估算代码。

建议可选明确回复投影（如replyProjection:interactive-v1），默认完整合同维持现有调用者；浏览器host显式请求，Rust render_state及hint partial patch同合同。不改变Game持久化字段、临床action校验或缓存seed。优先生成非active必要exam策略而不是完整生成再过滤。备选科室静态描述共享更复杂，先不做；第一方案达标即止。

## 后续 TDD/留存门禁

1. C1/C2/T2/W2/U/P1最终整合后，以相同engine源码构建真实full对照和候选包；固定RNG与save fixture逐动作对照persist原文、诊断/药械/报告/收据/死亡/时钟/床位、UID绑定与active options逐字段深等。覆盖active→检查/转介离床→满床等待→返回，术前/术中、留观、终局/跨班、回院历史收据、拒绝/重载；4,328四难度全病例、17,038反馈、新开局/设置失败及真实浏览器复盘标签不变。
2. 端到端Chromium逐项检查历史病历/检查分类、候诊/返床、通知、图鉴；为各policy写红绿，既验证DOM事实及按钮理由，也验证实际动作和存档，不只总分。
3. 第15步实际raw降≥25%；复杂班次host/UI p95均不劣同环境full超过10%，开局不退化。避免并发大任务干扰，同一环境交错full/projected至少31局，预热不计，记录原始时延、双方JS/WASM SHA和实际字节。行为/门禁失败撤回候选、保留测量报告，不冒充优化。WABT与完整本机runner必须通过；无CI、无推送。
