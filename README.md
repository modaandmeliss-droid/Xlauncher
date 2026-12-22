<p align="center">
  <img src="assets/cover.png" alt="XLauncher" width="180" />
</p>

<h1 align="center">XLauncher</h1>

<p align="center">Швидкий лаунчер Minecraft: Tauri 2, Rust і Svelte 5.</p>

## Можливості

- Інсталяції зі значками-блоками, які обираються під час створення
- Праворуч каталог Modrinth: моди, шейдери та ресурспаки лише під версію й завантажувач обраної інсталяції
- Vanilla з 1.12.2 і Fabric з 1.14, Java від Mojang завантажується автоматично
- Профіль зі скіном-кубом: нік і власний скін змінюються по кліку
- Пакет оптимізації (Fabric API, Sodium, Lithium, FerriteCore, ImmediatelyFast, Entity Culling, ModernFix)

## Чому запуск швидкий

| Крок | Що робиться |
| --- | --- |
| Перевірка файлів | Кеш `cache/files.json`: шлях, розмір і час зміни. SHA-1 рахується лише для нових або змінених файлів |
| Паралелізм | Аудит файлів через rayon у `spawn_blocking`, завантаження через tokio, 32 з'єднання, HTTP/2, один спільний `reqwest::Client` |
| Natives | Розпаковуються один раз, далі працює маркер `.extracted` |
| JVM | Налаштований G1GC, запуск без вікна консолі |
| Профілювання | Тривалість кожного кроку пишеться в `timings.log` у папці інсталяції |

## Збірка (Windows)

Потрібні Rust 1.80+, Node.js 20+ і WebView2.

```
npm install
npm run tauri dev
npm run tauri build
```

Інсталятор з'явиться в `src-tauri/target/release/bundle/nsis`.

## Структура

- `src-tauri/src/filecache.rs`: кеш метаданих і паралельний аудит
- `src-tauri/src/install.rs`: бібліотеки, асети, клієнт, Java
- `src-tauri/src/natives.rs`: одноразове розпакування natives
- `src-tauri/src/launch.rs`: аргументи JVM і запуск процесу
- `src-tauri/src/modrinth.rs`: пошук і встановлення з залежностями
- `src-tauri/src/skin.rs`: скін гравця
- `src-tauri/src/timings.rs`: замір етапів запуску
- `src/`: інтерфейс

Дані лаунчера лежать у `%APPDATA%\net.xlauncher.app`.
