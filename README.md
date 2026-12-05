<p align="center"><img src="icon.png" alt="Adventure Backpack icon" width="128" height="128"></p>

# Adventure Backpack for Sunrise

Wearable backpacks with fluid tanks, crafting and special abilities.

A native [Sunrise](https://playsunrise.net) port of Adventure Backpack 2 (GT: New Horizons fork). Alpha development
source for Sunrise Dev 814d486: it builds and starts, but most gameplay is not yet tested in game. No downloadable
release is available yet.

[Project page](https://joeypc6.github.io/AdventureBackpack-Sunrise/) · [Feature parity](PARITY.md) ·
[Known issues](https://joeypc6.github.io/AdventureBackpack-Sunrise/#known-issues) · [Changelog](CHANGELOG.md)

![Part of the backpack screen: storage slots, tool slots, crafting grid, tank gauges and sleeping bag button](docs/images/backpack-screen.png)

## What it adds

- **Backpack:** worn or placed as a block, with 48 slots, two fluid tanks, two tool slots, a crafting grid and a
  sleeping bag. 77 skins, several with abilities while worn.
- **Back items:** the copter pack and the coal jetpack.
- **Tools and gear:** hose, machete, clockwork crossbow, adventurer's gear, piston boots, inflatable boat, sleeping
  bag and camp fire.
- **Guide:** with the optional `guideme` mod, press W over an item to open its page.

## Building

`cargo sunrise-mod build` with the SDK for the Sunrise build pinned in `sunrise-mod.toml`. Unit tests:
`cargo test`. The scripts in `tools/` regenerate recipes, translations, guide pages and render assets.

## Licence and credits

LGPL-3.0, like the original. Sunrise port by Joeypc6, based on Adventure Backpack 2 by Darkona and the GT: New
Horizons contributors. See [LICENSE](LICENSE) and [NOTICE](NOTICE).
