# 宿主能力登记

基于 v4 cd3087b954 与 SDK 83628381。在 src/sim/ext_modules/props.rs 确认 Engage 依赖对象视角，SDK lib.rs 的 seen_by 接受 House，客户端 client_reads.rs 还重写视角。现用当前 TargetInRange 与 CanFireAtTarget，建议增加合法目标查询。现有 Placeable、Zone 和 Passable 只支持局部预筛，建议补路径前缀与出口诊断。

src/sim/ext_modules/orders.rs 和 SDK Order 未带调用方令牌。按命令及主体匹配最近尝试，不能证明归因。建议 Commanded 和 OrderRefused 回显 token。props.rs 的 factory_property 是阵营级类别，暂用独占类别承诺，建议提供生产者和产品标识。部署后只认世界目标，不继承身份，建议提供变换事件。

仍需探针确认弹体、动态武器、间谍、维修、占领、超时空及停机位权限。现有属性不能等同于效果证明。建议提供过滤后的动态关系、规则来源以及分页代次。未向上游提交任何修改。