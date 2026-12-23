# Hover and press feedback in LoomDesktop

This small [Loom document](row.loom) puts an action inside a row, a non-interactive badge above the row and a separate button below. It uses the built-in Day and Night palettes. The blue buttons deliberately give their text a different tint while active.

Both columns were rendered on the same Linux x86_64 machine with Swift 6.4.4 and the same GPUI capture library. The source revisions are [633ae730](https://github.com/TelegramMessenger/Loom/commit/633ae7302b7c2ddfedc00cbde94a44a3ba483e64) and [f2f99e2e](https://github.com/set-night/Loom/commit/f2f99e2e49dd39ee6b824db012dba47587fdadaf). Each frame is 352 × 128 points at 2×. These are headless renderer captures, without a window or pointer overlay.

## What to look for

- Hovering over Open used to light up the enclosing row as well. The row now keeps its resting background and the label turns white.
- Hovering over the badge used to hide the row highlight. The row now looks exactly as it does under a direct hover.
- Holding down the lower button changes the text tint along with the background. Previously the text blended into it.
- In both themes the resting image is identical before and after. Leaving either action restores it. Going through the row first draws exactly the same button state as moving to Open directly.

## Reproduction

Build LoomDesktop with GPUI capture enabled at each revision. Run the same command in this folder with the desired theme and the pointer steps from the table. The commands below use Bash.

```sh
capture() {
    local theme=$1 name=$2
    shift 2
    LoomDesktop row.loom --size 352x128 --scale 2 --theme "$theme" "$@" --wait 0.4 --shot "$theme-$name.png"
}
for theme in Day Night; do
    capture "$theme" rest
    capture "$theme" row --hover 60,38
    capture "$theme" badge --hover 224,38
    capture "$theme" button --hover 292,38
    capture "$theme" move --hover 60,38 --wait 0.4 --hover 292,38
    capture "$theme" leave --hover 292,38 --wait 0.4 --hover 2,2
    capture "$theme" press --mouse-down 174,94
    capture "$theme" release --mouse-down 174,94 --wait 0.4 --mouse-up 174,94 --hover 2,2
done
```

All 1,062 LoomDesktop tests passed on the second revision. The focused filter was `HoverTargetTests|StateContentTests|AnimationTests.testAFrameThatFollowsThePointerStillFadesTheHoverColor`. Windows, macOS and assistive technologies were not tested here.

## Day

| Pointer | Before | After |
| --- | --- | --- |
| At rest | ![Day before, At rest](before/day-rest.png) | ![Day after, At rest](after/day-rest.png) |
| Over the row | ![Day before, Over the row](before/day-row.png) | ![Day after, Over the row](after/day-row.png) |
| Over the badge | ![Day before, Over the badge](before/day-badge.png) | ![Day after, Over the badge](after/day-badge.png) |
| Over Open | ![Day before, Over Open](before/day-button.png) | ![Day after, Over Open](after/day-button.png) |
| Lower button held | ![Day before, Lower button held](before/day-press.png) | ![Day after, Lower button held](after/day-press.png) |
| Row to Open | ![Day before, Row to Open](before/day-move.png) | ![Day after, Row to Open](after/day-move.png) |
| Pointer moved away | ![Day before, Pointer moved away](before/day-leave.png) | ![Day after, Pointer moved away](after/day-leave.png) |
| Released and moved away | ![Day before, Released and moved away](before/day-release.png) | ![Day after, Released and moved away](after/day-release.png) |

## Night

| Pointer | Before | After |
| --- | --- | --- |
| At rest | ![Night before, At rest](before/night-rest.png) | ![Night after, At rest](after/night-rest.png) |
| Over the row | ![Night before, Over the row](before/night-row.png) | ![Night after, Over the row](after/night-row.png) |
| Over the badge | ![Night before, Over the badge](before/night-badge.png) | ![Night after, Over the badge](after/night-badge.png) |
| Over Open | ![Night before, Over Open](before/night-button.png) | ![Night after, Over Open](after/night-button.png) |
| Lower button held | ![Night before, Lower button held](before/night-press.png) | ![Night after, Lower button held](after/night-press.png) |
| Row to Open | ![Night before, Row to Open](before/night-move.png) | ![Night after, Row to Open](after/night-move.png) |
| Pointer moved away | ![Night before, Pointer moved away](before/night-leave.png) | ![Night after, Pointer moved away](after/night-leave.png) |
| Released and moved away | ![Night before, Released and moved away](before/night-release.png) | ![Night after, Released and moved away](after/night-release.png) |
