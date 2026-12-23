# Profile tabs after scrolling in LoomDesktop

The same [profile recipe](https://github.com/TelegramMessenger/Loom/blob/83f9a2afd16a949330b8b6f83a3cb7b32db4525e/Sources/LoomCompiler/Docs/recipes/profile.recipe.loom#L66-L71) was run in Day and Night with no changes to the document, test data or assets.

| Version | Day after scrolling | Day after a click | Night after scrolling | Night after a click |
| --- | --- | --- | --- | --- |
| [Before](https://github.com/TelegramMessenger/Loom/commit/83f9a2afd16a949330b8b6f83a3cb7b32db4525e) | ![Media, tabs offscreen](before/profile-Day.png) | ![Media unchanged](before/links-Day.png) | ![Media, tabs offscreen](before/profile-Night.png) | ![Media unchanged](before/links-Night.png) |
| [After](https://github.com/set-night/Loom/commit/17c62db30e811be0e29ebecb6754245daaa44a86) | ![Media selected](after/profile-Day.png) | ![Links selected](after/links-Day.png) | ![Media selected](after/profile-Night.png) | ![Links selected](after/links-Night.png) |

## Reproduce

Build [LoomDesktop](https://github.com/TelegramMessenger/Loom/tree/83f9a2afd16a949330b8b6f83a3cb7b32db4525e/Devkit/desktop) with the capture feature on each revision. From the repository root, set `bin` to the executable, `out` to a new output folder and run the following commands in Bash.

```bash
mkdir -p "$out"
for theme in Day Night
do
    args=(Sources/LoomCompiler/Docs/recipes/profile.recipe.loom --size 400x640 --scale 1 --theme "$theme" --scroll 180,400,0,-400 --wait 0.15)
    "$bin" "${args[@]}" --shot "$out/profile-$theme.png"
    "$bin" "${args[@]}" --click 200,106 --wait 0.15 --shot "$out/links-$theme.png"
    "$bin" "${args[@]}" --tap tab-1 --wait 0.15 --shot "$out/tap-$theme.png"
done
```

Before the fix, the first two PNGs in each theme are byte-identical. The last command exits with an error because `tab-1` is outside the viewport at x 133, y −168, width 133, height 37. After the fix, the same click selects Links. The PNG from the direct tap is byte-identical to the click in each theme.

```bash
cmp "$out/links-Day.png" "$out/tap-Day.png"
cmp "$out/links-Night.png" "$out/tap-Night.png"
```

Recorded on Linux x86_64 using Swift 6.4.4, Debug and GPUI `3712f2b5` with the same capture library for both versions. These are headless captures of the built-in recipe, without an account or the Telegram app. The files here are independent of the source branch. Run `sha256sum -c SHA256SUMS` in this directory to check them.
