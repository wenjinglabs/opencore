# 原生内容包的第一个静态 pilot

这是独立编写的九纸合一本书配方，使用 vanilla 物品 ID，不包含第三方源码、
素材、音频、Java 类或本地代码。目标为历史 Starling 97dd365 的
horizon-mod.toml / api 0.2 / .hmod schema；根据该 pin 上游 fixture 与原生
shaped recipe parser 设计。配方输出 1 本是我们自己的选择，并非已验证
某个历史第三方模组的完全兼容复刻。

```sh
python3 -B package.py --output /tmp/opencore-survival-pilot.hmod
```

只做 manifest/JSON/ZIP 结构检查。后续真正的游戏验收：3×3 各放一张
纸合成一本书并消耗9张纸；缺一格、混入其它物品不命中；原版其它配方保留；
关闭/重新载入后规则消失；在 Android 原生游戏中复验。尚未执行原生引擎
的读取器，**没有宣称可玩**。第二步是独立耕地规则，保留原版 RNG、
mobGriefing、权限/摔伤和其它钩子的顺序；若旧 API 不能读取装备/状态，
先做原生引擎 hook，不复制后续受限源码。
