# 长截图：双向拼接与回看

关键区别是**识别滚动方向不等于能在同一张图里反复折返**。iPaste 用已经拼好的长图定位，上一帧只提供候选位置。回到已截区，不写像素；越过边界，只增加越界的高度。

## 开源实现对照

日期是调研时仓库所选提交的日期（按提交者时区），不是对应功能的发布日期。链接固定到阅读过的源码版本。

| 仓库 | 提交日期 | 与双向拼接有关的做法 |
| --- | --- | --- |
| [mark-shot](https://github.com/jswysnemc/mark-shot/blob/6500e216d4b81b9e8dd7d55cea08ec1a91a53c50/crates/shot-stitch/src/algorithm.rs#L489) | 2026-12-21 | 相邻帧估计与成图矛盾时，复查两端、搜索已知位置，区分重新定位与新增内容。 |
| [MSnip](https://github.com/xy-tuoren/MSnip/blob/72da49d2b13d3f502570ecbb328e7ce4b897f490/Sources/MSnipCore/ScrollViewTracker.swift#L24) | 2026-12-20 | [共享页面坐标](https://github.com/xy-tuoren/MSnip/blob/72da49d2b13d3f502570ecbb328e7ce4b897f490/Sources/MSnipCore/ScrollBidirectionalStitcher.swift#L47)，用历史地标找回视口，多个落点冲突时不强行拼接。 |
| [jiffshot](https://github.com/Devolutions/jiffshot/blob/c40dbf2bfbea497110c906a3c0800a110f4acfdc/crates/jiffshot-capture/src/stitch.rs#L128) | 2026-12-19 | 跨帧判断固定页眉、页脚，避免每屏粘贴一次。 |
| [omasnap](https://github.com/omacom/omasnap/blob/f6af4dd2f6815dd5c14dd4fa9f67bc9ade415470/src/stitch.cpp#L1349) | 2026-12-17 | 可以识别正反方向，但写入后限制换向，不适合直接用来做往返拼接。 |
| [rust-screenshot](https://github.com/dhiorns15/rust-screenshot/blob/9d1eb34dfdda6233731a052f9b5c89bfcb4d53c5/src/stitch.rs#L40) | 2026-12-13 | 行特征过滤纯色区域，避开固定栏。 |
| [Gloside](https://github.com/zjsheng/Gloside/blob/a802c81d63cd70a15a72df1da8983abf0bce85bb/src/overlay/scroll_capture.rs#L132) | 2026-12-13 | 没有重叠时保留上一个可用位置，回滚后继续。 |
| [ShareX](https://github.com/ShareX/ShareX/blob/9a806cad31da045b8d474f406a2ddc20280a86df/ShareX.ScreenCaptureLib/ScrollingCaptureManager.cs#L248) | 2026-11-30 | 比较相邻采集结果，按重叠带合成；可作为单向追加的对照。 |
| [better-shot](https://github.com/KartikLabhshetwar/better-shot/blob/0e005e9ce4bcf0c35f6672367e659039bbb85f90/Sources/Capture/ScrollFrameAnalyzer.swift#L95) | 2026-10-24 | 识别滚动条宽度和静止顶栏，减少边缘干扰。 |
| [scrollshot](https://github.com/xutianyi1999/scrollshot/blob/71eed25cec0a5aa475174c918d6f2d83b811ec85/src/stitch.rs#L117) | 2026-08-18 | 分开判断停滞、滚动进展与重叠，处理稀疏文档。 |

## iPaste 的位置规则

- [取帧](../src-tauri/src/capture/live/feed.rs)：长截图独立取帧，目标间隔 28 ms。控制条每次请求补充有限的读取许可，按选区大小最多预读 1–4 帧；按时间顺序拼完一批才更新一次预览。暂停和完成消化已取的帧，撤回和取消丢弃余帧。

- [定位](../src-tauri/src/capture/live/scroll/landmarks.rs)：长图每行保留 96 个亮度采样，最高 32,767 行约 3 MiB。分块选取移动边缘，优先定位相邻的小幅滚动。快速跨屏、特征冲突或失配恢复时检索整张成图，优先使用只出现一次的局部特征，跳过高频图案。
- [复核](../src-tauri/src/capture/live/scroll/alignment.rs)：上一帧位移与全图检索都只提供候选。按候选与长图的[真实重叠](../src-tauri/src/capture/live/scroll/alignment/overlap.rs)复核，排除静止栏，按列对比明暗变化，必要时再匹配首尾。缺乏重叠或多个位置难以区分时，保留原图和最后可信位置。
- [写入](../src-tauri/src/capture/live/scroll.rs)：长图高 `H`，视口高 `h`，定位后的视口顶部为 `y`。`0 ≤ y ≤ H − h` 只移动预览上的半透明视口；`y < 0` 向上补 `−y` 行；`y > H − h` 向下补 `y + h − H` 行。接缝处同步替换图像与行特征，撤销时一并还原。
