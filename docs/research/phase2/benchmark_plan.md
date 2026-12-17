# 公平 benchmark（据报告重建）
固定 engine revision、SDK revision、rules hash、map、seed、side/country、起始资金、fog、control domains、tick cap、opponent、command restrictions、WASM budget、构建参数。显式 AUTOPLAY_HONEST=1；同 engine/rules 的可运行比较未建立前不得宣称 parity。
先测当前 SkyLyn，再测改进版及 honest v4；固定 seed 配对并交换出生点/阵营，训练 seeds 与独立 holdout 隔离。预注册样本量、parity margin、超时/平局处理和主要指标；不得事后挑 seed。报告胜负平、Wilson 95% CI（明确分母及平局处理），配对差异用适合配对设计的方法。
指标：first refinery/WF/combat unit、income/min、idle cash、affordable-but-idle production、miner delivery/loss/recovery、damage dealt/taken/value lost、overkill、in-range firing ratio、response latency、specialist completion、native refusal、timeout、duplicate irreversible orders、host calls、budget high-water、peak memory、action trace hash。
建议规模测试 32/128/129/256/512+ entities（新增工程建议），记录 p50/p95/p99 callback cost、budget exhaustion、snapshot completeness、staleness、长局内存及确定性。native CPU 与 WASM fuel 分别报告。
验收：不可逆重复命令=0；不完整 snapshot 不产生负事实；P0 S2、核心 S3；holdout 胜率满足预注册 parity margin 且经济/交换率/响应无系统性退化。超越 v4 要求独立多地图多阵营 holdout 的统计及工程显著改善，可靠性、视野与预算不退化。
