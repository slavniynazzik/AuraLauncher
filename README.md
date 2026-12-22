# AuraLauncher

Лаунчер Minecraft для сервера **AuraCraft** (Windows, Electron). Тёмно-бордовый дашборд с новостями, статистикой, онлайном и запуском ванильного Minecraft **1.21.11** в один клик.

## Возможности

- Вход по логину и паролю прямо в лаунчере; сессия хранится зашифрованной (`safeStorage`) в главном процессе.
- Запуск ванильного Minecraft 1.21.11 (Java 21) с быстрым входом на сервер через `--quickPlayMultiplayer` (фолбэк `--server/--port` для старых версий).
- Автоматическая загрузка Temurin JRE 21, библиотек, ассетов и клиента с проверкой SHA-1; докачка, ретраи и атомарная запись файлов.
- Поддержка `authlib-injector` (закреплён v1.2.8, SHA-256 проверяется) для входа через собственный Yggdrasil-бэкенд.
- Встроенный демо-бэкенд: лаунчер полностью работает без сервера (вход любым логином от 2 символов и паролем от 4 символов).
- Статистика игры по дням, достижения, список игроков онлайн, новости сервера, журнал запуска.
- Строгая изоляция renderer: `contextIsolation`, `sandbox`, `nodeIntegration: false`, CSP, IPC только с проверки отправителя и валидацией zod.

## Стек

| Слой | Технологии |
| --- | --- |
| Монорепо | pnpm 10 workspaces, TypeScript 5.9 |
| Desktop | Electron 45, esbuild, electron-builder 26 (NSIS, x64) |
| Renderer | Vue 2.7, Vuetify 2.7 (prebuilt CSS + объект темы, без SASS-сборки), Vite 5.4 |
| Тесты | Vitest 3 |
| Общие пакеты | `@aura/shared`, `@aura/downloader`, `@aura/minecraft-core`, `@aura/java`, `@aura/authlib`, `@aura/auth`, `@aura/mock-backend` |

Пакеты подключаются как TypeScript-исходники (`exports: "./src/index.ts"`), поэтому esbuild, Vite и Vitest резолвят их напрямую, без промежуточной сборки.

## Требования

- Windows 10/11 x64
- Node.js **20+** (проверено на 26.x) и pnpm 10 (`corepack enable` или `npm i -g pnpm@10.33.0`)
- Для запуска игры нужен доступ в интернет (Mojang, Adoptium) и установленная Java не требуется — JRE 21 скачивается автоматически.

## Команды

```powershell
pnpm install        # установка зависимостей
pnpm dev            # Vite dev server + watch main/preload + Electron (HMR)
pnpm build          # сборка renderer (Vite) и main/preload (esbuild) в apps/desktop/dist
pnpm start          # запуск собранного приложения (Electron)
pnpm typecheck      # tsc --noEmit по всем пакетам и приложениям
pnpm test           # Vitest: правила, аргументы запуска, downloader, схемы, API, статистика
pnpm package        # сборка + NSIS-установщик в release/AuraLauncher-Setup-0.1.0.exe
```

Иконка приложения — `apps/desktop/build/icon.ico` (она же ресурс `win.icon` для установщика и иконка окна в dev-режиме). `pnpm package` также кладёт распакованную версию в `release/win-unpacked/AuraLauncher.exe`.

В dev-режиме Vuetify подключается из исходников `vuetify/lib` (`optimizeDeps.exclude`), чтобы плагин `vuetifyCssOnly` из `apps/renderer/vite.config.ts` успевал подменить его SASS-импорты; сборка использует тот же плагин.

Если `electron.exe` не появился после `pnpm install` (pnpm может блокировать postinstall-скрипты), выполните `node node_modules/electron/install.js`.

## Структура

```
apps/
  desktop/            Electron: main-процесс, preload, electron-builder.yml
  renderer/           Vue 2 + Vuetify интерфейс (страницы, компоненты, стор)
packages/
  shared/             Доменные типы, zod-схемы, IPC-каналы, AuraBridge
  downloader/         downloadFile (ретраи, .part, SHA-1/SHA-256, атомарный rename), runPool, downloadBatch
  minecraft-core/     Манифест версий, правила библиотек, аргументы JVM/игры, нативы, ассеты
  java/               Поиск Java 21 и загрузка Temurin JRE (Adoptium API v3)
  authlib/            Загрузка и валидация authlib-injector, Yggdrasil-аргументы
  auth/               HTTP-клиент бэкенда (HttpBackendApi)
  mock-backend/       Демо-реализация бэкенда (DemoBackend)
scripts/
  build.mjs           Vite build + копирование renderer в apps/desktop/dist/renderer + esbuild
  dev.mjs             Vite dev server, esbuild watch, запуск и перезапуск Electron
```

## Как устроен запуск

1. **Сессия.** Если до истечения access-токена меньше 2 минут, сессия обновляется через `refresh`; при ошибке пользователь возвращается на экран входа.
2. **Данные.** Параллельно запрашиваются `getServer()`, `getLauncherConfig()`, `getClientManifest(accessToken)`.
3. **Java.** Ищется Temurin JRE 21 в кэше, при отсутствии скачивается с Adoptium и распаковывается. Можно указать свой `java.exe` в настройках (версия проверяется).
4. **Файлы.** Версия 1.21.11 резолвится через манифест Mojang (`inheritsFrom` поддерживается), библиотеки фильтруются по правилам ОС, затем параллельно (пул) скачиваются библиотеки, ассеты, клиент и файлы из `client/manifest` бэкенда. Существующие файлы проверяются по SHA-1 и не перекачиваются.
5. **authlib-injector.** Если бэкенд вернул `yggdrasilRoot`, скачивается закреплённый `authlib-injector-1.2.8.jar` (SHA-256) и добавляется `-javaagent:<jar>=<root>`, а `userType` становится `mojang`. В демо-режиме (`yggdrasilRoot: null`) агент не используется.
6. **Запуск.** `java -Xms… -Xmx… <jvm args> net.minecraft.client.main.Main <game args>` с окружением `APPDATA` внутри каталога инстанса; при `minimizeOnLaunch` окно лаунчера сворачивается. Вывод процесса построчно попадает в журнал запуска.

## Расположение данных

| Что | Путь |
| --- | --- |
| Настройки, сессия, статистика, инстанс | `%APPDATA%\AuraLauncher\` (`config/settings.json`, `config/session.bin`, `data/stats.json`, `instances/main`) |
| Общий кэш | `%LOCALAPPDATA%\AuraLauncher\cache\` (`libraries`, `assets`, `versions`, `java`, `authlib`) |
| Нативы | `%APPDATA%\AuraLauncher\instances\main\natives` |

Крупные файлы в кэше переживают переустановку лаунчера. Сессия шифруется средствами ОС (`safeStorage`); если шифрование недоступно, файл сессии не сохраняется и токены остаются только в памяти.

## Демо-режим и подключение бэкенда

Если поле «Базовый адрес API» в настройках пустое, используется встроенный `DemoBackend`: вход принимает любые логин (от 2 символов) и пароль (от 4 символов), новости и сервер — фиксированные данные, `client/manifest` пуст, а игра запускается без `authlib-injector` (обычный офлайн-профиль). Refresh-токен демо-режима самодостаточен, поэтому сессия сохраняется между перезапусками.

При указании `http(s)://…` в настройках включается `HttpBackendApi`. Контракт:

| Метод и путь | Назначение | Ответ |
| --- | --- | --- |
| `POST /v1/auth/login` | Вход | `{ accessToken, refreshToken, expiresIn, profile: { uuid, name, skinUrl? }, yggdrasilRoot }` |
| `POST /v1/auth/refresh` | Обновление сессии | то же, что для входа |
| `POST /v1/auth/logout` | Выход (Bearer access-токен), best-effort | `204` |
| `GET /v1/server` | Данные сервера | `ServerInfo` |
| `GET /v1/news` | Новости | `NewsItem[]` |
| `GET /v1/client/manifest` | Файлы клиента (Bearer access-токен) | `{ version, files: [{ path, url, sha1, size }] }` |
| `GET /v1/launcher/config` | Версия, Java, память по умолчанию | `{ version, javaMajor, memoryMb }` |

Тело запросов с телом — JSON. Ошибки — не-2xx с JSON `{ "message": "…" }`. Запросы к auth: `{ login, password }` и `{ refreshToken }`. Все типы описаны в `packages/shared/src/index.ts` (`BackendApi`, `Session`, `ServerInfo`, `NewsItem`, `ClientManifest`, `LauncherConfig`).

> Бэкенда пока нет: контракт зафиксирован, а демо-режим позволяет проверить весь интерфейс и запуск игры. Для игры через собственный Yggdrasil-провайдер сервер логина должен вернуть `yggdrasilRoot` (например, `https://auth.aura-craft.example/api`).

## Безопасность

- `BrowserWindow`: `frame: false`, `contextIsolation: true`, `sandbox: true`, `nodeIntegration: false`, `webSecurity: true`; навигация и новые окна запрещены (внешние `https://`-ссылки открываются системным браузером).
- Renderer не делает сетевых запросов: производственная CSP содержит `connect-src 'none'`, `script-src 'self'`, `object-src 'none'`, `base-uri 'none'`, `form-action 'none'`.
- Preload предоставляет только `window.aura` (`AuraBridge`) через `contextBridge`; токены и сессия в renderer не передаются.
- Каждый `ipcMain.handle` проверяет `event.sender === mainWindow.webContents`, а вход и настройки дополнительно валидируются zod-схемами.
- Данные сессии и настройки пишутся атомарно (временный файл + rename). Пути файлов из `client/manifest` проверяются на выход за пределы каталога инстанса.

## Ограничения

- Платформа — только Windows x64 (NSIS-установщик); пути и нативы рассчитаны на Windows.
- Только ванильный клиент 1.21.11 без модов, Forge/Fabric/NeoForge и выбора нескольких версий.
- Один сервер (AuraCraft), задаваемый бэкендом.
- Демо-режим не проверяет пароль и не подходит для продакшена; для реальной авторизации нужен бэкенд по контракту выше.
- Установщик не подписан сертификатом — при первом запуске Windows SmartScreen может показать предупреждение.
