# Round 08 - Operational Recovery
Cumulative overlay on original implementation archive, includes R02-R08.
Autonomous idle completion becomes Waiting; Copilot completion unchanged.
Existing foreign building queue waits. Authorized multiple yards share one
building lane. Construction failures cancel task, mark unknown gateway attempt
and cool down 180 ticks; unresolved scopes remain fenced, not blindly retried.
No automatic cancellation or takeover of a native queue.
Regional defence anchors include ready refineries and weapons factories.
Rule-positive IsBaseDefense and UnitRepair facilities classified; defense
build preference during raids, repair facility after radar/tech when affordable.
Refinery placement ranks bounded visible ore sample among native placeable cells.
This is local siting, not remote expansion or new MCV production.
No engineer capture, unit repair dispatch, transport board/unload wiring:
existing policy modules do not establish host execution capability.
No claim of restored full v4 operational parity. Unknown gateway scopes can
remain blocked; failed collect still terminal. Existing R07 risks remain.
Three Rust regression tests added, not executed. Python gate rerun only.
R12: verify prolonged idle, loss recovery, multi-yard, queue ownership,
ore placement, defence/repair classification, operation budget and regressions.
