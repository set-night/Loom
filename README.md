# Explicit press ripples in LoomDesktop

These are captures of the same [button](button.loom) on Linux x86_64, with no account or other data. The card is 260 × 60 points with 18-point corners. Press at (66, 60) in a 320 × 120 window.

- [Before](before) comes from [d3b339e4](https://github.com/TelegramMessenger/Loom/commit/d3b339e456590594cd3d02ea7d65a1595a4e23a4).
- [After](after) comes from [275c5062](https://github.com/set-night/Loom/commit/275c50623b826056ff889610c1cfecc78070b4df).
- Both use Swift 6.4.4 and the capture-enabled GPUI build from the same base.

Set `bin` to a LoomDesktop executable built with capture and `out` to a fresh directory. Run once with each build.

```bash
mkdir -p "$out"
for th in Day Night; do
    args=(button.loom --size 320x120 --scale 2 --theme "$th")
    "$bin" "${args[@]}" --shot "$out/$th-rest.png"
    args+=(--mouse-down 66,60)
    "$bin" "${args[@]}" --wait 0.05 --shot "$out/$th-start.png"
    "$bin" "${args[@]}" --wait 0.7 --shot "$out/$th-full.png"
    "$bin" "${args[@]}" --wait 0.7 --mouse-up 66,60 --wait 0.1 --shot "$out/$th-fade.png"
    "$bin" "${args[@]}" --wait 0.7 --mouse-up 66,60 --wait 0.3 --shot "$out/$th-end.png"
done
```

Originally the row dimmed uniformly. The 50 ms and 700 ms images during the press were identical. After the change the circle starts under the pointer, spreads behind the label and count, and fades on release. The rest and end images are byte-identical across both builds for each theme. The fixtures and captures are kept separate from the implementation.

