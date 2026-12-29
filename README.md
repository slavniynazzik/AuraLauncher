# AuraLauncher

[![Release](https://img.shields.io/github/v/release/slavniynazzik/AuraLauncher?label=release&color=e45a4f)](https://github.com/slavniynazzik/AuraLauncher/releases)
[![CI](https://github.com/slavniynazzik/AuraLauncher/actions/workflows/ci.yml/badge.svg)](https://github.com/slavniynazzik/AuraLauncher/actions/workflows/ci.yml)
[![Platform](https://img.shields.io/badge/platform-Windows%20x64-0078D6?logo=windows&logoColor=white)](#установка)
[![Tauri](https://img.shields.io/badge/Tauri-2.13-24C8DB?logo=tauri&logoColor=white)](https://tauri.app)
[![License](https://img.shields.io/github/license/slavniynazzik/AuraLauncher?color=34d399)](LICENSE)

Лаунчер Minecraft для сервера **AuraCraft** (Windows, Tauri 2 + Rust). Тёмно-бордовый дашборд с новостями, статистикой, онлайном и запуском Minecraft **26.3 с Fabric Loader** в один клик.

Текущая версия — **0.1.0**. История изменений: [CHANGELOG.md](CHANGELOG.md).

## Скриншоты

| Главная | Профиль игрока |
| --- | --- |
| ![Главная](docs/screenshots/home.jpg) | ![Профиль игрока](docs/screenshots/profile.jpg) |
| **Админ-панель** | **Настройки** |
| ![Админ-панель](docs/screenshots/admin.jpg) | ![Настройки](docs/screenshots/settings.jpg) |

## Установка

1. Скачайте установщик [`AuraLauncher_0.1.0_x64-setup.exe`](https://github.com/slavniynazzik/AuraLauncher/releases/download/v0.1.0/AuraLauncher_0.1.0_x64-setup.exe) со страницы [релизов](https://github.com/slavniynazzik/AuraLauncher/releases/tag/v0.1.0).
2. Запустите установщик — установка идёт в профиль текущего пользователя (права администратора не нужны) и занимает несколько секунд.
3. При первом запуске откроется экран входа. В демо-режиме доступны админ-аккаунты **`Admin` / `AuraAdmin2026!`** и **`Owner` / `AuraOwner2026!`**, а также регистрация обычного игрока.
4. Установленная Java не требуется: Temurin JRE 25 скачается автоматически при первом запуске игры.

> [!NOTE]
> Установщик не подписан сертификатом, поэтому Windows SmartScreen может показать предупреждение «Неизвестный издатель». Нажмите «Подробнее» → «Выполнить в любом случае». Портативная сборка `AuraLauncher-0.1.0-x64-portable.zip` (запуск без установки) также приложена к релизу.

## Возможности

- Регистрация и вход по логину и паролю прямо в лаунчере; сессия хранится зашифрованной средствами Windows (DPAPI, `CryptProtectData`) в Rust-ядре.
- Личный кабинет: скин (загрузка PNG 64×64 или https-ссылка), тип скина Classic/Slim, данные аккаунта, роль и статистика.
- Два встроенных админ-аккаунта в демо-режиме (`Admin` и `Owner`) с отдельной вкладкой «Админ-панель» (доступна только роли `admin`): файлы клиента (моды `.jar` и текстурпаки `.zip` по ссылке или загрузкой до 32 МБ), статистика сервера из плагина Newspaper (TPS, MSPT, память, аптайм, игроки онлайн) и whitelist.
- Очистка устаревших файлов клиента: после успешной синхронизации манифеста лаунчер удаляет из инстанса файлы, которые ранее применялись, но исчезли из `client/manifest` (список хранится в `data/applied-manifest.json`).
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
| Демо-данные админки | `%APPDATA%\AuraLauncher\data\` (`client-files.json`, `client-files/<id>.bin`, `whitelist.json`) |
| Применённые файлы клиента | `%APPDATA%\AuraLauncher\data\applied-manifest.json` |
| Общий кэш | `%LOCALAPPDATA%\AuraLauncher\cache\` (`libraries`, `assets`, `versions`, `java`, `authlib`) |
| Нативы | `%APPDATA%\AuraLauncher\instances\main\natives` |
| Профиль WebView2 | `%LOCALAPPDATA%\ru.auracraft.launcher\EBWebView` |

Крупные файлы в кэше переживают переустановку лаунчера. Сессия шифруется DPAPI (`CryptProtectData` с флагом `CRYPTPROTECT_UI_FORBIDDEN`, маркер формата `AURA1`); если защита ОС недоступна, используется обычный JSON-файл. Запись файлов атомарная (временный файл + rename).

## Демо-режим и подключение бэкенда

Если поле «Базовый адрес API» в настройках пустое, используется встроенный `DemoBackend`:

- работает регистрация (логин 3–16 символов: латинские буквы, цифры, `_`; пароль от 6 символов) и вход; пароли хранятся только как `scrypt`-хеши;
- аккаунты, роли и скины сохраняются в `%APPDATA%\AuraLauncher\data\demo-accounts.json`;
- при первом запуске создаются два админ-аккаунта: **`Admin` / `AuraAdmin2026!`** и **`Owner` / `AuraOwner2026!`** (роль `admin`); обычные зарегистрированные аккаунты получают роль `player`;
- новости и сервер — фиксированные данные, а игра запускается без `authlib-injector` (обычный офлайн-профиль);
- refresh-токен самодостаточен, поэтому сессия сохраняется между перезапусками;
- админ-функции полностью работают локально: файлы клиента (`client-files.json`, blob-файлы `data/client-files/<id>.bin`) раздаются встроенным loopback HTTP-сервером `127.0.0.1:<порт>/demo-files/<id>` (порт выбирается случайно при старте) — существующий загрузчик скачивает их без изменений, а версия манифеста получает вид `26.3+rev<N>`; при добавлении по ссылке файл реально скачивается с указанного http(s)-адреса (до 32 МБ), при загрузке — принимается Base64;
- whitelist хранится в `data/whitelist.json` (при первом запуске заполняется демо-игроками), статистика Newspaper эмулируется с пометкой `simulated: true` и источником `newspaper`, обновляясь при каждом запросе.

Роль `admin` открывает в боковом меню вкладку «Админ-панель» с тремя разделами: файлы клиента (добавление/удаление, автоочистка у игроков при следующем запуске), статистика сервера (Newspaper, автообновление раз в 30 с) и whitelist (добавление/удаление игроков). В HTTP-режиме роль выдаёт только бэкенд, клиент лишь отображает её; все админ-методы требуют Bearer-токен администратора и проверяются как в Rust-ядре, так и на бэкенде.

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
| `GET /v1/admin/client-files` | Манифест клиента для админа (Bearer админа) | `ClientManifest` |
| `POST /v1/admin/client-files` | Добавить/заменить файл (`{ path, url? }` или `{ path, contentBase64? }`, до 32 МБ) | `ClientManifest` |
| `DELETE /v1/admin/client-files?path=…` | Удалить файл из манифеста | `ClientManifest` |
| `GET /v1/admin/server-stats` | Агрегированная статистика Newspaper | `ServerStats` |
| `GET /v1/admin/whitelist` | Whitelist сервера | `Whitelist` |
| `POST /v1/admin/whitelist` | Добавить игрока (`{ name }`) | `Whitelist` |
| `DELETE /v1/admin/whitelist?name=…` | Убрать игрока | `Whitelist` |

Тело запросов с телом — JSON. Ошибки — не-2xx с JSON `{ "message": "…" }`. `profile.role` принимает `player` или `admin` (любое другое значение трактуется как `player`); `skinUrl` — `data:image/png;base64,…` (PNG-скин) или `https://`-ссылка, пустая строка в `PATCH /v1/profile` удаляет скин; `skinModel` — `classic` или `slim`. Админ-методы (`/v1/admin/*`) требуют Bearer access-токен пользователя с ролью `admin` (иначе `401`/`403`). Допустимые пути клиентских файлов: `mods/<имя>.jar` и `resourcepacks/<имя>.zip` (буквы, цифры, `_`, `-`, `.`, `+`, скобки и пробелы; без `..` и вложенных каталогов). `ServerStats` (`source: "newspaper"`) содержит `tps`, `mspt`, `uptimeSeconds`, `online`, `maxOnline`, `players[{ name, pingMs }]`, `memoryUsedMb`, `memoryMaxMb`, `javaVersion`, `serverVersion`, `simulated`, `connected`, `updatedAt`; `Whitelist` — `{ enabled, entries: [{ name, uuid, addedAt }] }`. В демо-режиме Newspaper не требуется; в HTTP-режиме бэкенд должен отдавать эти данные из плагина Newspaper. Типы контракта описаны в `packages/shared/src/index.ts` (`AuraBridge`, `CHANNELS`) и `crates/shared/src/lib.rs` (`BackendApi`, `Session`, `Profile`, `ServerInfo`, `NewsItem`, `ClientManifest`, `LauncherConfig`, `NewClientFile`, `OnlinePlayer`, `ServerStats`, `WhitelistEntry`, `Whitelist`).

> Бэкенда пока нет: контракт зафиксирован, а демо-режим позволяет проверить весь интерфейс и запуск игры. Для игры через собственный Yggdrasil-провайдер сервер логина должен вернуть `yggdrasilRoot` (например, `https://auth.aura-craft.example/api`).

## Безопасность

- Окно Tauri без системной рамки (`decorations: false`); перетаскивание и двойной клик по заголовку реализованы через команды `window_start_dragging` / `window_toggle_maximize`. В WebView2 нет Node.js и preload-скрипта: `window.aura` создаётся в renderer адаптером `apps/renderer/src/app/bridge.ts` поверх `@tauri-apps/api`.
- Capability `default` выдана только окну `main` и содержит лишь `core:default`, `core:event:default`, `core:window:default` и разрешения на перетаскивание/минимизацию/разворачивание/закрытие. Плагины shell/fs/http не подключены.
- Навигация WebView заблокирована плагином `aura-navigation-guard`: разрешены только `http://tauri.localhost` (production), `tauri://localhost` и `about:blank`, а в dev-сборке — `http://localhost:5173`.
- Строгая CSP: production — `connect-src 'self' ipc: http://ipc.localhost`, `script-src 'self'`, `img-src 'self' data:`, `font-src 'self' data:`, `object-src 'none'`, `base-uri 'none'`, `form-action 'none'`, `frame-src 'none'`; dev дополнительно разрешает Vite (`ws://localhost:5173 http://localhost:5173`). CSP продублирована в `tauri.conf.json` и `vite.config.ts`, включён `freezePrototype: true`.
- Все Tauri-команды принимают `serde_json::Value` и валидируются в Rust (`validate_login_input`, `validate_register_input`, `validate_profile_patch`, `validate_settings_patch`, `is_valid_client_file_path`, `validate_new_client_file`, `validate_whitelist_name`); ошибки возвращаются строками. Роль `admin` назначает только бэкенд, renderer не может её запросить или изменить.
- Админ-команды (`admin_client_files`, `admin_add_client_file`, `admin_remove_client_file`, `admin_server_stats`, `admin_whitelist`, `admin_whitelist_add`, `admin_whitelist_remove`) сначала проверяют сессию (при необходимости обновляют её) и роль `admin` в Rust, затем вызывают бэкенд; бэкенд повторно проверяет Bearer-токен и роль. Входные данные админки валидируются в Rust и TS (zod): только пути `mods/*.jar` / `resourcepacks/*.zip`, http(s)-ссылки, Base64 до 32 МБ (`MAX_CLIENT_FILE_UPLOAD_BYTES`), ник 3–16 символов.
- Токены и сессия живут только в Rust-ядре (`AppState`) и в зашифрованном `session.bin`; в renderer передаётся только `Profile`. Демо-пароли хранятся как `scrypt`-хеши.
- Пути файлов из `client/manifest` проверяются на выход за пределы каталога инстанса (`resolve_inside`). При удалении устаревших клиентских файлов удаляются только валидные пути `mods/`/`resourcepacks/` из `applied-manifest.json`, которых больше нет в текущем манифесте. Настройки, сессия и статистика пишутся атомарно.
- Приложение одноэкземплярное (`tauri-plugin-single-instance`): повторный запуск фокусирует уже открытое окно. При остановке игры и закрытии лаунчера JVM завершается вместе с дочерними процессами.

## Ограничения

- Платформа — только Windows x64 (NSIS-установщик); пути, DPAPI и нативы рассчитаны на Windows.
- Только клиент 26.3 с Fabric Loader: без Forge/NeoForge и выбора нескольких версий; моды и текстурпаки подключаются через `client/manifest` бэкенда (админ-панель добавляет только `mods/<имя>.jar` и `resourcepacks/<имя>.zip`).
- Статистика Newspaper в HTTP-режиме требует реализации `GET /v1/admin/server-stats` на бэкенде (в демо-режиме метрики эмулируются).
- Один сервер (AuraCraft), задаваемый бэкендом.
- Демо-режим хранит аккаунты локально и подходит только для проверки интерфейса; для реальной авторизации нужен бэкенд по контракту выше. Встроенные админ-пароли из демо-режима не должны использоваться на продакшене.
- Установщик не подписан сертификатом — при первом запуске Windows SmartScreen может показать предупреждение.

## Лицензия

Проект распространяется по лицензии [MIT](LICENSE). © 2026 AuraCraft.
