# MHGU Rumble

Hit-accurate rumble for [MHGURecomp](https://github.com/morerokk/MHGURecomp), the PC port of Monster Hunter Generations Ultimate.

你的手柄会在攻击打中怪物的瞬间震动，而不是按下按钮的时候。

> [!IMPORTANT]
> **A plugin, not a standalone.** It needs MHGURecomp 0.21.x (game 1.4.0) and hooks that port's hit system. Pure rumble: no game files are modified — delete the `.nro` and everything is gone.
>
> **插件而非独立模组。** 需要 MHGURecomp 0.21.x（游戏 1.4.0），钩住的是重编译版的命中系统。纯震动：不改任何游戏文件——删掉 `.nro` 即彻底移除。

## English

### Why

The game itself doesn't rumble when your attacks land, which costs MHGU a lot of its impact feel. This mod gives it back. It works well even on devices where the rumble isn't great to begin with — the Steam Deck, for example, has modest motors, but the feedback still comes through clearly. If you play with a DualSense or an Xbox controller, it's the perfect experience.

### What it does

MHGU Rumble is a small Forge plugin that connects the game's hit system to your controller. When one of your attacks actually lands on a monster, the controller rumbles. Whiffs and startup frames stay silent.

The rumble follows the damage of the hit: light hits give a short tick, medium hits get a longer pulse, heavy hits get the biggest one. Low frequencies carry the weight, high frequencies add detail. The whole thing rides on the game's own vibration stream, so monster roars and scripted rumble play normally, and the Vibration option in the game settings still decides whether you feel anything at all.

A few more details:

- Only your hits rumble. Other players' and Palicoes' attacks don't touch your controller.
- All 14 weapon types work, melee and ranged. Bow and bowgun shots get a shorter, sharper buzz.
- Nothing else in the game is changed. No graphics, no FX, no gameplay tweaks.

### Status

v0.1. Hit-accurate rumble works across all 14 weapons. The light/medium/heavy tiers are tuned for solo hunting on Steam Deck (built-in controller); shots give a short pulse. Windows is untested — MHGURecomp runs there too, but the rumble path hasn't been verified.

### Installing

Grab `mhgu_rumble.nro` from [Releases](../../releases) (or from this repo's root), then copy it into your MHGURecomp folder:

```
data/romfs/nativeNX/plugins/mhgu_rumble.nro
```

Create the `plugins` folder if it isn't there. Launch the game and check `log.txt`; you should see this line:

```
mhgu-rumble v0.1 hooks installed
```

Then turn on Vibration in the game's options and hunt.

If you use a mod manager that follows the atmosphere folder layout, put the file at `mods/mhgu-rumble/romfs/nativeNX/plugins/mhgu_rumble.nro` instead.

### Requirements

- MHGURecomp 0.21.x with mhgu-forge 2.0 plugin support (game version 1.4.0)
- A controller with rumble
- Tested on Steam Deck (Linux); MHGURecomp also runs on Windows

### Tuning

The strength thresholds are constants at the top of `source/src/lib.rs`. Change them and rebuild with `cargo forge build --release` (Rust nightly plus the arm-none-eabi linker):

| Constant | Default | Meaning |
|---|---|---|
| T_MED | 8 | damage below this is a light hit |
| T_HEAVY | 20 | below this is medium, above is heavy |
| T_SLAM | 30 | the biggest hits start at this damage |
| SHOT_DUR_NUM / SHOT_DUR_DEN | 3 / 4 | shot rumble duration scale |

### Notes

- The thresholds are tuned for solo hunting. Party hunts deal more damage per hit, so you may want to raise them a little.
- The hook addresses are pinned to MHGURecomp master fc6f465. A game update could break them, in which case they need to be found again.
- To remove the mod, delete the .nro file. Nothing else is touched.

### License

MIT. The full buildable project is in `source/`.

### Credits

- [morerokk/MHGURecomp](https://github.com/morerokk/MHGURecomp) for the port, and its hitsync.c runtime layout
- [mhgu-forge](https://crates.io/crates/mhgu-forge) for the plugin runtime
- The Bayonetta 2 and God of War 3 rumble mods, which is where the idea of hit-accurate rumble with light and heavy tiers came from

## 中文

### 为什么

原因很简单：游戏本身不支持攻击命中时的震动，打击感因此损失了不少。这个模组把命中震动补了回来，而且在 Deck 这种震动功能不算好的设备上也能给出很棒的手感。如果你有一个 DualSense 或者 Xbox 手柄，那将是完美的体验。

### 功能

MHGU Rumble 是个小插件，把游戏的命中系统接到手柄上。你的攻击打中怪物，手柄就震；挥空或者还在起手，就安安静静。

震感跟着伤害走：轻击是一小下，中击是更长的脉冲，重击给最大的一记。低频负责分量感，高频负责细节。整个震动叠在游戏自己的震动流上面，所以怪物的怒吼、剧情演出的震动都照常播放，游戏设置里的振动开关也依然管着一切。

另外几点：

- 只震你自己的命中，队友和艾露猫的攻击不会动你的手柄。
- 十四种武器全支持，近战和远程都行。弓箭和弩炮的命中是更短更脆的一下。
- 游戏其他东西都不动：不改画面、不改特效、不改玩法。

### 状态

v0.1。十四种武器的命中震动都已工作。轻/中/重三档是按 Deck（内置手柄）单人狩猎调的；射击是短脉冲。Windows 未验证——MHGURecomp 在 Windows 上也能跑，但震动路径还没实测过。

### 安装

从 [Releases](../../releases)（或仓库根目录）下载 `mhgu_rumble.nro`，放进 MHGURecomp 游戏目录：

```
data/romfs/nativeNX/plugins/mhgu_rumble.nro
```

没有 `plugins` 文件夹就新建一个。启动游戏后看 `log.txt`，出现下面这行就是加载成功了：

```
mhgu-rumble v0.1 hooks installed
```

然后在游戏选项里打开振动，开猎。

如果你用按 atmosphere 目录结构管理的模组管理器，就放到 `mods/mhgu-rumble/romfs/nativeNX/plugins/mhgu_rumble.nro`。

### 环境

- MHGURecomp 0.21.x（游戏版本 1.4.0），需要 mhgu-forge 2.0 插件支持
- 带马达的手柄
- Steam Deck（Linux）实测通过；MHGURecomp 在 Windows 上也能跑

### 调参

震感阈值都是 `source/src/lib.rs` 开头的常量，改完用 `cargo forge build --release` 重新构建（需要 Rust nightly 和 arm-none-eabi 链接器）：

| 常量 | 默认值 | 含义 |
|---|---|---|
| T_MED | 8 | 伤害低于这个是轻击 |
| T_HEAVY | 20 | 低于是中击，高于是重击 |
| T_SLAM | 30 | 最重的命中从这个伤害开始 |
| SHOT_DUR_NUM / SHOT_DUR_DEN | 3 / 4 | 射击震动的时长缩放 |

### 说明

- 阈值是按单人狩猎调的。组队时伤害普遍更高，可以把阈值往上提一提。
- 钩子地址锚定在 MHGURecomp master fc6f465，游戏更新后可能要对一遍新地址。
- 想卸载就把 .nro 删掉，游戏不留任何痕迹。

### 许可

MIT，完整可构建工程在 `source/` 里。

### 致谢

- [morerokk/MHGURecomp](https://github.com/morerokk/MHGURecomp)：PC 重编译版和 hitsync.c 运行时布局
- [mhgu-forge](https://crates.io/crates/mhgu-forge)：插件运行时
- 《猎天使魔女 2》和《战神 3》的震动模组：命中即震、按轻重分档这个思路的来源