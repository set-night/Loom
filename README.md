# Linear media controls in LoomDesktop

This captures the same two documents on Linux x86_64 before and after the change for [#1562](https://github.com/TelegramMessenger/Loom/issues/1562). The base is `8c2a6c998ea0bcdbfd439a189016996a6ad5861a`. The change is `47f03e9e85b8c5426386c7c598f0795fcfa02c93`. Both use Swift 6.4.4 and the same capture-enabled GPUI library.

From this folder, set `bin` to one LoomDesktop executable and `out` to a new directory. Repeat with the other executable and a separate directory.

```bash
mkdir -p "$out"
for theme in Day Night; do
    for seconds in 0 10 41 60; do
        "$bin" bars.loom --theme "$theme" --size 360x260 --scale 2 --hover 5,5 --wait "$seconds" --shot "$out/$theme-$seconds.png"
    done
done
```

The first two rows show a loaded range and the difference between fetching and preview. The third starts 20 seconds into a one-minute clip. The last requests a minimum progress width even at zero.

In the before images the third slider keeps a white thumb at the left. After the change the blue segment starts one third across, reaches halfway after ten seconds, and stops at the right edge. At 41 and 60 seconds the images match exactly in each palette. The track spans x = 40 to 680 pixels. The right edge of the solid blue center line is at x = 252, 359, 679 and 679, excluding the antialiased edge.

For a check with real time, run `"$bin" live.loom --theme Day --size 360x128` in an X11 session. Without input, the progress bar should fill in four seconds and stay full. Both examples use synthetic playback state and require no media or account.
