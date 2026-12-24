# AuraLauncher

Лаунчер Minecraft для сервера **AuraCraft** (Windows, Tauri 2 + Rust). Тёмно-бордовый дашборд с новостями, статистикой, онлайном и запуском Minecraft **26.3 с Fabric Loader** в один клик.

## Возможности

- Регистрация и вход по логину и паролю прямо в лаунчере; сессия хранится зашифрованной средствами Windows (DPAPI, `CryptProtectData`) в Rust-ядре.
- Личный кабинет: скин (загрузка PNG 64×64 или https-ссылка), тип скина Classic/Slim, данные аккаунта, роль и статистика.
- Два встроенных админ-аккаунта в демо-режиме (`Admin` и `Owner`) с отдельной вкладкой «Админ-панель» (доступна только роли `admin`).
- Запуск Minecraft 26.3 с Fabric Loader (последний стабильный билд из Fabric Meta, `fabric-loader-0.20.1-26.3`) и Java 25, быстрый вход на сервер через `--quickPlayMultiplayer` (фолбэк `--server/--port` для старых версий).
- Автоматическая загрузка Temurin JRE 25, библиотек, ассетов, клиента и библиотек Fabric Loader с проверкой SHA-1; докачка, ретраи и атомарная запись файлов.
- Поддержка `authlib-injector` (закреплён v1.2.8, SHA-256 проверяется) для входа через собственный Yggdrasil-бэкенд.
- Встроенный демо-бэкенд: лаунчер полностью работает без сервера — регистрация, вход, роли и скины хранятся в `%APPDATA%\AuraLauncher\data\demo-accounts.json`.
- Статистика игры по дням, достижения, список игроков онлайн, новости сервера, журнал запуска.
- Строгая изоляция renderer: WebView2 без Node.js и preload, строгая CSP, узкий набор Tauri-разрешений, блокировка навигации за пределы приложения, валидация всех входных данных в Rust.

## Стек

| Слой | Технологии |
| --- | --- |
| Монорепо | pnpm 10 workspaces, TypeScript 5.9 |
| Desktop | Tauri 2.13 (Rust workspace, WebView2), NSIS-установщик (x64) |
| Renderer | Vue 2.7, Vuetify 2.7 (prebuilt CSS + объект темы, без SASS-сборки), Vite 5.4, `@tauri-apps/api` 2.13 |
| Rust-ядро | `crates/shared`, `downloader`, `minecraft-core`, `java`, `authlib`, `auth`, `mock-backend`; окно/команды/запуск игры — `apps/desktop/src-tauri` |
| Контракт renderer | `packages/shared` — типы `AuraBridge`, каналы событий и zod-схемы |
| Тесты | Vitest 3 (TS-контракт и мост) + `cargo test` (Rust-крейты и ядро лаунчера) |

## Требования

- Windows 10/11 x64 (WebView2 Runtime; в Windows 11 уже установлен).
- Node.js **20+** (проверено на 26.x) и pnpm 10 (`corepack enable` или `npm i -g pnpm@10.33.0`).
- Rust (stable) с целевой платформой `x86_64-pc-windows-msvc` и компоновщиком MSVC (Visual Studio Build Tools), **либо** портативный тулчейн `cargo-xwin` + `llvm-mingw` в `%LOCALAPPDATA%\aura-toolchain` — `scripts/tauri-env.mjs` подхватывает его автоматически. Принудительно нативный тулчейн: `$env:AURA_TAURI_NATIVE='1'`.
- Для запуска игры нужен доступ в интернет (Mojang, Fabric Meta, Adoptium) и установленная Java не требуется — JRE 25 скачивается автоматически.

## Команды

```powershell
pnpm install        # установка зависимостей (включая @tauri-apps/cli и @tauri-apps/api)
pnpm dev            # Vite dev server + Tauri (HMR)
pnpm build          # production-сборка renderer + Rust-ядра + NSIS-установщик
pnpm package        # то же, что build
pnpm typecheck      # tsc --noEmit по renderer и packages/shared
pnpm test           # Vitest: zod-схемы и адаптер AuraBridge
cargo test --workspace   # Rust-тесты (крейты + ядро лаунчера)
```

`pnpm build` / `pnpm package` кладут установщик в `target/x86_64-pc-windows-msvc/release/bundle/nsis/AuraLauncher_0.1.0_x64-setup.exe` (при сборке через портативный `cargo-xwin`; при нативном тулчейне — `target/release/bundle/nsis/`).

Если `cargo-xwin` используется в окружении без MSVC, тесты собираются командой `cargo xwin test --workspace --no-run --target x86_64-pc-windows-msvc`; готовые test-exe из `target/x86_64-pc-windows-msvc/debug/` запускаются напрямую (запуск через wine-раннер cargo-xwin на Windows не работает).

В dev-режиме Vuetify подключается из исходников `vuetify/lib` (`optimizeDeps.exclude`), чтобы плагин `vuetifyCssOnly` из `apps/renderer/vite.config.ts` успевал подменить его SASS-импорты; production-сборка использует тот же плагин.

## Структура

```
apps/
  desktop/
    src-tauri/          Tauri 2: tauri.conf.json, capabilities, иконки, Rust-ядро
      src/lib.rs        сборка приложения, single-instance, окно, навигация, shutdown
      src/app.rs        Tauri-команды (bootstrap, auth, profile, settings, launch, window)
      src/state.rs      AppState: сессия, настройки, статистика, публичные данные
      src/launcher.rs   запуск/остановка Minecraft, загрузка файлов, надзор за JVM
      src/{paths,store,stats,session_store,backend,channels}.rs
  renderer/             Vue 2 + Vuetify интерфейс (страницы, компоненты, стор)
    src/app/bridge.ts   адаптер window.aura (AuraBridge) поверх @tauri-apps/api
crates/
  shared/               Доменные модели, валидаторы, BackendApi, LaunchState, BootstrapData
  downloader/           downloadFile (ретраи, .part, SHA-1/SHA-256, атомарный rename), runPool, downloadBatch
  minecraft-core/       Манифест версий, Fabric Meta, правила библиотек, аргументы JVM/игры, нативы, ассеты
  java/                 Поиск Java 25 и загрузка Temurin JRE (Adoptium API v3)
  authlib/              Загрузка и валидация authlib-injector, Yggdrasil-аргументы
  auth/                 HTTP-клиент бэкенда (HttpBackendApi)
  mock-backend/         Демо-реализация бэкенда (DemoBackend)
packages/
  shared/               TypeScript-контракт: AuraBridge, CHANNELS, zod-схемы
scripts/
  build.mjs             tauri build (Vite production build + Rust + NSIS)
  dev.mjs               tauri dev (Vite dev server + Rust debug)
  tauri-env.mjs         выбор тулчейна (нативный MSVC или cargo-xwin + llvm-mingw)
```

## Как устроен запуск

1. **Сессия.** Если до истечения access-токена меньше 2 минут, сессия обновляется через `refresh`; при ошибке сессия очищается и пользователь возвращается на экран входа.
2. **Данные.** Параллельно запрашиваются `getServer()`, `getLauncherConfig()`, `getClientManifest(accessToken)`.
3. **Версия и Fabric.** Ванильная версия (`26.3`) резолвится через манифест Mojang, затем с Fabric Meta берётся последний стабильный Fabric Loader, его профиль (`fabric-loader-<loader>-<mc>`) сливается с ванильным манифестом: `mainClass` становится `net.fabricmc.loader.impl.launch.knot.KnotClient`, добавляются библиотеки и JVM-аргументы Fabric. Нужная версия Java берётся из `javaVersion.majorVersion` манифеста (для 26.3 — 25).
4. **Java.** Ищется Temurin JRE 25 в кэше, при отсутствии скачивается с Adoptium и распаковывается. Можно указать свой `java.exe` в настройках (версия проверяется).
5. **Файлы.** Библиотеки (включая библиотеки Fabric из Maven `maven.fabricmc.net`) фильтруются по правилам ОС, затем параллельно (пул) скачиваются библиотеки, ассеты, клиент и файлы из `client/manifest` бэкенда. Клиентский jar хранится под ванильным id (`versions/26.3/26.3.jar`), даже если запускается Fabric-профиль. Существующие файлы проверяются по SHA-1 и не перекачиваются.
6. **authlib-injector.** Если бэкенд вернул `yggdrasilRoot`, скачивается закреплённый `authlib-injector-1.2.8.jar` (SHA-256) и добавляется `-javaagent:<jar>=<root>`, а `userType` становится `mojang`. В демо-режиме (`yggdrasilRoot: null`) агент не используется.
7. **Запуск.** `java -Xms… -Xmx… <jvm args> net.fabricmc.loader.impl.launch.knot.KnotClient <game args>` с окружением `APPDATA` внутри каталога инстанса; при `minimizeOnLaunch` окно лаунчера сворачивается. Вывод процесса построчно попадает в журнал запуска. При остановке или закрытии лаунчера дерево процессов JVM завершается принудительно (`taskkill /T /F`).

## Расположение данных

| Что | Путь |
| --- | --- |
| Настройки, сессия, статистика, инстанс | `%APPDATA%\AuraLauncher\` (`config/settings.json`, `config/session.bin`, `data/stats.json`, `instances/main`) |
| Общий кэш | `%LOCALAPPDATA%\AuraLauncher\cache\` (`libraries`, `assets`, `versions`, `java`, `authlib`) |
| Нативы | `%APPDATA%\AuraLauncher\instances\main\natives` |
| Профиль WebView2 | `%LOCALAPPDATA%\ru.auracraft.launcher\EBWebView` |

Крупные файлы в кэше переживают переустановку лаунчера. Сессия шифруется DPAPI (`CryptProtectData` с флагом `CRYPTPROTECT_UI_FORBIDDEN`, маркер формата `AURA1`); если защита ОС недоступна, используется обычный JSON-файл. Запись файлов атомарная (временный файл + rename).

## Демо-режим и подключение бэкенда

Если поле «Базовый адрес API» в настройках пустое, используется встроенный `DemoBackend`:

- работает регистрация (логин 3–16 символов: латинские буквы, цифры, `_`; пароль от 6 символов) и вход; пароли хранятся только как `scrypt`-хеши;
- аккаунты, роли и скины сохраняются в `%APPDATA%\AuraLauncher\data\demo-accounts.json`;
- при первом запуске создаются два админ-аккаунта: **`Admin` / `AuraAdmin2026!`** и **`Owner` / `AuraOwner2026!`** (роль `admin`); обычные зарегистрированные аккаунты получают роль `player`;
- новости и сервер — фиксированные данные, `client/manifest` пуст, а игра запускается без `authlib-injector` (обычный офлайн-профиль);
- refresh-токен самодостаточен, поэтому сессия сохраняется между перезапусками.

Роль `admin` открывает в боковом меню вкладку «Админ-панель». Сейчас это каркас под будущие функции (игроки, новости, сервер, модерация); в HTTP-режиме роль выдаёт бэкенд, клиент лишь отображает её.

При указании `http(s)://…` в настройках включается `HttpBackendApi`. Контракт:

| Метод и путь | Назначение | Ответ |
| --- | --- | --- |
| `POST /v1/auth/login` | Вход | `{ accessToken, refreshToken, expiresIn, profile: { uuid, name, role?, skinUrl?, skinModel? }, yggdrasilRoot }` |
| `POST /v1/auth/register` | Регистрация (`{ login, password }`) | то же, что для входа; новые пользователи получают роль `player` |
| `POST /v1/auth/refresh` | Обновление сессии (`{ refreshToken }`) | то же, что для входа |
| `POST /v1/auth/logout` | Выход (Bearer access-токен), best-effort | `204` |
| `PATCH /v1/profile` | Скин и модель (Bearer access-токен), тело `{ skinUrl?, skinModel? }` | обновлённый `Profile` |
| `GET /v1/server` | Данные сервера | `ServerInfo` |
| `GET /v1/news` | Новости | `NewsItem[]` |
| `GET /v1/client/manifest` | Файлы клиента (Bearer access-токен) | `{ version, files: [{ path, url, sha1, size }] }` |
| `GET /v1/launcher/config` | Версия, Java, память по умолчанию | `{ version, javaMajor, memoryMb }` |

Тело запросов с телом — JSON. Ошибки — не-2xx с JSON `{ "message": "…" }`. `profile.role` принимает `player` или `admin` (любое другое значение трактуется как `player`); `skinUrl` — `data:image/png;base64,…` (PNG-скин) или `https://`-ссылка, пустая строка в `PATCH /v1/profile` удаляет скин; `skinModel` — `classic` или `slim`. Типы контракта описаны в `packages/shared/src/index.ts` (`AuraBridge`, `CHANNELS`) и `crates/shared/src/lib.rs` (`BackendApi`, `Session`, `Profile`, `ServerInfo`, `NewsItem`, `ClientManifest`, `LauncherConfig`).

> Бэкенда пока нет: контракт зафиксирован, а демо-режим позволяет проверить весь интерфейс и запуск игры. Для игры через собственный Yggdrasil-провайдер сервер логина должен вернуть `yggdrasilRoot` (например, `https://auth.aura-craft.example/api`).

## Безопасность

- Окно Tauri без системной рамки (`decorations: false`); перетаскивание и двойной клик по заголовку реализованы через команды `window_start_dragging` / `window_toggle_maximize`. В WebView2 нет Node.js и preload-скрипта: `window.aura` создаётся в renderer адаптером `apps/renderer/src/app/bridge.ts` поверх `@tauri-apps/api`.
- Capability `default` выдана только окну `main` и содержит лишь `core:default`, `core:event:default`, `core:window:default` и разрешения на перетаскивание/минимизацию/разворачивание/закрытие. Плагины shell/fs/http не подключены.
- Навигация WebView заблокирована плагином `aura-navigation-guard`: разрешены только `http://tauri.localhost` (production), `tauri://localhost` и `about:blank`, а в dev-сборке — `http://localhost:5173`.
- Строгая CSP: production — `connect-src 'self' ipc: http://ipc.localhost`, `script-src 'self'`, `img-src 'self' data:`, `font-src 'self' data:`, `object-src 'none'`, `base-uri 'none'`, `form-action 'none'`, `frame-src 'none'`; dev дополнительно разрешает Vite (`ws://localhost:5173 http://localhost:5173`). CSP продублирована в `tauri.conf.json` и `vite.config.ts`, включён `freezePrototype: true`.
- Все Tauri-команды принимают `serde_json::Value` и валидируются в Rust (`validate_login_input`, `validate_register_input`, `validate_profile_patch`, `validate_settings_patch`); ошибки возвращаются строками. Роль `admin` назначает только бэкенд, renderer не может её запросить или изменить.
- Токены и сессия живут только в Rust-ядре (`AppState`) и в зашифрованном `session.bin`; в renderer передаётся только `Profile`. Демо-пароли хранятся как `scrypt`-хеши.
- Пути файлов из `client/manifest` проверяются на выход за пределы каталога инстанса (`resolve_inside`). Настройки, сессия и статистика пишутся атомарно.
- Приложение одноэкземплярное (`tauri-plugin-single-instance`): повторный запуск фокусирует уже открытое окно. При остановке игры и закрытии лаунчера JVM завершается вместе с дочерними процессами.

## Ограничения

- Платформа — только Windows x64 (NSIS-установщик); пути, DPAPI и нативы рассчитаны на Windows.
- Только клиент 26.3 с Fabric Loader: без Forge/NeoForge и выбора нескольких версий; сторонние моды подключаются через `client/manifest` бэкенда (файлы кладутся в каталог инстанса, например `mods/`).
- Один сервер (AuraCraft), задаваемый бэкендом.
- Демо-режим хранит аккаунты локально и подходит только для проверки интерфейса; для реальной авторизации нужен бэкенд по контракту выше. Встроенные админ-пароли из демо-режима не должны использоваться на продакшене.
- Установщик не подписан сертификатом — при первом запуске Windows SmartScreen может показать предупреждение.
