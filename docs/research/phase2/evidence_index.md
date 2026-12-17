# 证据索引（报告正文重建，非原始日志）
- 外层 HEAD 522395a98918e1cd4244c2711ee2fbaa2afcff90；子模块 23ac6d4f2f7d2cd66acc38497010d9b40ea63906；独立快照更新且无 Git。v4 HEAD 6559518d0cdb877ddd1f1afbb90e291ac2043399，工作树非 clean；SDK 83628381d659f7b490ebba450504f7770864b642。engine 对应 revision 待 probe。
- adapters/vera20k-bot/src/lib.rs:38–44、117：House::order 出口、every=5；SeatHouse/ControlDomains gate。
- adapters/shared/host.rs::collect：4×32 分页；MIN_BUDGET=90000；198–202 ActorId.incarnation=0。
- src/core/gateway.rs：Attempt.native、submitted；receipt 以 subject + kind 唯一匹配。
- src/ra2/runtime.rs 及 runtime/service、reinforce、front：生产接线；对照 l0 policies 的真实 caller。
- v4 src/sim/control/brain.rs：read-only brain；src/sim/strategy/assist/mod.rs:1293、1674–1677、1856–1860：观察、pass 顺序、仲裁过滤；AUTOPLAY_HONEST 默认 true。
- 报告称 verify_extraction.py 通过 472 文件 hash/length 及 boundary；test_native_smoke.py 12 项通过（Python harness，不是 native gameplay）。Rust/Cargo/WASM build、native S2、完整 S3 本轮 Not Run。validate_release 缺 --engine-zip 退出 2，不算通过。
- 原报告 ZIP SHA256：skylyn-vera20k 043014ffc1e37f0bba27714630107a0d793bf7aeec00974bdb64512fc6faa010；skylyn ab412f29be87e56021da3d52bf2a24ddd051870c2072d8af74d42b7577285cc6；v4 46fdb7669a976b97515cf682978246b780d2a9c269a31286edf00493edb738c3。
- 上游参考：https://github.com/YuriPlanet/vera20k ；https://github.com/YuriPlanet/wasm-sdk 。所有行号及结论以本地当前代码复核为准。
