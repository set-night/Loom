# Desktop text layout on Linux

Before is `ca82f988c3439bf6e75171b16b5f92b498d65859`. After is `d45888591979a2d16f0ad012f1d5a7f7a7da6906`. Both were built with the capture feature and Swift 6.4.4 on Linux x86_64. Use the matching Desktop host library for each revision.

```sh
LoomDesktop rtl.loom --theme Day --size 460x270 --scale 2 --wait 0 --shot rtl-Day.png
LoomDesktop wallet.loom --theme Day --size 680x390 --scale 2 --wait 0 --shot wallet-Day.png
```

Repeat with Night. The first scene includes a size change, an inline attachment, truncation, a number and a mixed-direction span background. The attachment is a placeholder in this isolated example.

The second scene uses the [wallet layout](https://github.com/TelegramMessenger/telegram-macos/blob/19d2bd819be9d176077a6f279a71372f48ec419e/packages/WalletUI/Sources/WalletUI/Loom/wallet.receive.loom) and [address component](https://github.com/TelegramMessenger/telegram-macos/blob/19d2bd819be9d176077a6f279a71372f48ec419e/skins/desktop-base/components/ReceiveAddressRing.loom) with a synthetic string. The wide viewport makes the line ending visible. At 332 pt the straight line extends outside the viewport until LoomDesktop supports text on a path.
