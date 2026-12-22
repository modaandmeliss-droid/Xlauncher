<p align="center">
  <img src="assets/cover.png" alt="XLauncher" width="180" />
</p>

<h1 align="center">XLauncher</h1>

<p align="center">Fast Minecraft launcher built with Tauri 2, Rust, and Svelte 5.</p>

<p align="center">
  <a href="https://github.com/modaandmeliss-droid/Xlauncher/releases/latest"><strong>⬇️ Download for Windows</strong></a>
  ·
  <a href="https://github.com/modaandmeliss-droid/Xlauncher/releases">All releases</a>
</p>

> Windows installer downloads are published automatically when a version tag (for example, `v0.1.1`) is pushed.

## Features

- Installations with block icons chosen during creation
- Modrinth catalog on the right: mods, shaders, and resource packs filtered specifically for the selected installation's version and loader
- Vanilla from 1.12.2 and Fabric from 1.14, with Mojang's Java downloaded automatically
- Profile with a cube skin preview: nickname and custom skin can be changed with a click
- Optimization pack (Fabric API, Sodium, Lithium, FerriteCore, ImmediatelyFast, Entity Culling, ModernFix)

I’m just experimenting with Rust, so I can’t promise the launcher will work perfectly, but it has passed all my tests and bug hunts.

## Why launching is fast

| Step | What it does |
| --- | --- |
| File verification | `cache/files.json` cache: path, size, and modification time. SHA-1 is calculated only for new or modified files |
| Parallelism | File audit via rayon in `spawn_blocking`, downloads via tokio, 32 connections, HTTP/2, single shared `reqwest::Client` |
| Natives | Extracted once, then tracked by a `.extracted` marker |
| JVM | Tuned G1GC, launched without a console window |
| Profiling | Duration of each step is written to `timings.log` in the installation folder |

## Building (Windows)

Requires Rust 1.80+, Node.js 20+, and WebView2.

```bash
npm install
npm run tauri dev
npm run tauri build
```

The installer will appear in `src-tauri/target/release/bundle/nsis`.

## Structure

- `src-tauri/src/filecache.rs`: metadata cache and parallel audit
- `src-tauri/src/install.rs`: libraries, assets, client, Java
- `src-tauri/src/natives.rs`: one-time natives extraction
- `src-tauri/src/launch.rs`: JVM arguments and process launch
- `src-tauri/src/modrinth.rs`: search and installation with dependencies
- `src-tauri/src/skin.rs`: player skin
- `src-tauri/src/timings.rs`: launch step timing
- `src/`: user interface

Launcher data is stored in `%APPDATA%\\net.xlauncher.app`.

## Creating a release

1. Update the version in `package.json`, `src-tauri/Cargo.toml`, and `src-tauri/tauri.conf.json` so they match.
2. Create and push a version tag, for example:

   ```bash
   git tag v0.1.1
   git push origin v0.1.1
   ```

3. GitHub Actions builds the Windows NSIS installer and attaches the `.exe` to the GitHub Release.
4. Download the latest installer from the button at the top of this README.

## License

**Copyright © 2026 XLauncher**

All Rights Reserved.

XLauncher is proprietary software.

No part of this project may be copied, modified, distributed, published, or used without prior written permission from the copyright holder.

All rights reserved.
