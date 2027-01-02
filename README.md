# <img src="apps/renderer/public/flame.png" width="42" alt=""> AuraLauncher

[![Release](https://img.shields.io/github/v/release/slavniynazzik/AuraLauncher?label=release&color=e45a4f)](https://github.com/slavniynazzik/AuraLauncher/releases)
[![CI](https://github.com/slavniynazzik/AuraLauncher/actions/workflows/ci.yml/badge.svg)](https://github.com/slavniynazzik/AuraLauncher/actions/workflows/ci.yml)
[![Platform](https://img.shields.io/badge/platform-Windows%20x64-0078D6?logo=windows&logoColor=white)](#установка)
[![Tauri](https://img.shields.io/badge/Tauri-2.13-24C8DB?logo=tauri&logoColor=white)](https://tauri.app)
[![License](https://img.shields.io/github/license/slavniynazzik/AuraLauncher?color=34d399)](LICENSE)

**AuraLauncher** — лаунчер сервера AuraCraft для Windows x64. Он готовит Minecraft 26.3 с Fabric, загружает моды и ресурспаки и добавляет AuraCraft в список серверов. На главной видны новости, онлайн, пинг и игровая статистика. В разделе «Карта мира» можно открыть BlueMap, переключиться между мирами и развернуть карту на весь экран.

**[Установщик Windows x64](https://github.com/slavniynazzik/AuraLauncher/releases/download/v1.11.2/AuraLauncher_1.11.2_x64-setup.exe)** · [Portable ZIP](https://github.com/slavniynazzik/AuraLauncher/releases/download/v1.11.2/AuraLauncher-1.11.2-x64-portable.zip) · [Релиз 1.11.2](https://github.com/slavniynazzik/AuraLauncher/releases/tag/v1.11.2) · [История изменений](CHANGELOG.md)

## Установка

1. Запустите установщик или распакуйте ZIP в отдельную папку. Запустите `aura-launcher.exe`, оставив рядом `WebView2Loader.dll`.
2. Войдите с паролем PAL в связанный аккаунт или попросите администратора добавить ваш ник в белый список и выдать код. Код действует 15 минут. Для регистрации нужен пароль от 6 до 128 символов.
3. Нажмите **Играть**. Лаунчер проверит файлы сборки, при необходимости загрузит Java 25 и подключится к AuraCraft.

Если после перезапуска сервера появилась форма входа, используйте прежние ник и пароль. Новый код не нужен. При недоступности API проверьте состояние сервера у администратора. Журнал запуска находится в разделе загрузок.

## Диагностика и восстановление

В настройках откройте [Центр восстановления](docs/recovery.md), чтобы проверить файлы, восстановить клиент или запустить игру без личных модов. При сбое лаунчер предложит действия по сообщениям Minecraft и Fabric.

AuraBridge 1.11.0 запоминает вход на срок до семи суток. Для автовхода PAL используйте кнопку «Играть». При прямом подключении действуют правила авторизации сервера.

## Моя сборка · 1.11.0

В боковой панели нажмите на куб. Во вкладке «Мои файлы» можно включить необязательные компоненты, добавить свои JAR или ZIP до 64 МиБ, временно отключить файл или убрать его в папку `.aura-removed` экземпляра. Выбор сохраняется на этом компьютере. Обязательные серверные файлы заблокированы от изменений в меню.

В [Modrinth 2.0](docs/modrinth-1.9.md) доступны моды Fabric, ресурспаки и шейдеры Iris. Выбирайте версию, смотрите галерею и зависимости, сохраняйте проекты в избранное. Для личных файлов доступны обновления, отключение и откат. Перевод через Google Переводчик сохраняется локально. Автоперевод включается отдельно.

Для серверной папки AuraClient нужен AuraBridge 1.8.0 или новее. [Структура папок](server-plugin/README.md).

## Моды и обновления

В «Загрузках» нажмите **Обновить сборку**, чтобы скачать файлы без запуска Minecraft. При нажатии «Играть» проверка выполняется автоматически. Администратор публикует моды и ресурспаки в проводнике клиента. Для файлов AuraBridge проверяются размер и SHA-256 из адреса файла. Содержимое манифеста устанавливается в папки `mods` и `resourcepacks` игрового экземпляра. Ресурспак при необходимости включите в настройках Minecraft. После синхронизации лаунчер удаляет из сборки пути, исключённые из предыдущего манифеста. Храните личные файлы под отдельными именами.

С версии 1.8.3 лаунчер сравнивает релиз GitHub с фактической версией сборки. Версии до 1.7.0 нужно обновить вручную один раз. В Windows x64 лаунчер проверяет GitHub при запуске. Можно повторить проверку в «Загрузках». С версии 1.11.2 кнопка «Проверить обновления» устанавливает доступную версию и перезапускает лаунчер. Фоновая проверка не прерывает работу. Во время игры перезапуск недоступен. Для замены EXE нужны права на запись в его папку. При проблемах с сетью можно пользоваться текущей версией.

## Возможности

| Раздел | Что можно сделать |
| --- | --- |
| Новости | Читать статьи с Markdown, искать по тексту и фильтровать по категориям |
| Игра | Настроить память, выбрать Java и подключиться к сохранённому серверу |
| Вход | Получить одноразовое подтверждение PAL при запуске через «Играть» |
| Админка | Публиковать и редактировать новости, выдавать приглашения, управлять белым списком, банами и правами операторов, смотреть статистику игроков и следить за TPS и памятью |
| Проводник клиента | Добавлять, заменять и удалять моды и ресурспаки до 32 МБ |
| Проводник сервера | Просматривать вложенные папки плагинов и текстовые конфиги до 512 КБ без передачи этих файлов игрокам |

## Сервер AuraBridge

Для восстановления доступа выберите игрока в белом списке и нажмите «Сбросить пароль». Код действует 15 минут. Владелец вводит его на вкладке «Регистрация» вместе с новым паролем и, если включена 2FA, кодом из приложения.

Чтобы пригласить игрока, откройте «Админ-панель → Белый список и регистрация», введите ник и нажмите «Добавить и выдать код». Скопируйте одноразовый код и передайте его лично владельцу ника. Срок действия — 15 минут.

Игрокам нужен только лаунчер. Для работы админки требуется [AuraBridge 1.11.0](https://github.com/slavniynazzik/AuraLauncher/releases/download/v1.11.0/AuraBridge-1.11.0.jar) на Paper 26.3 с Java 25. Требуется установленный PAL 0.1.3. [Инструкция для администратора](server-plugin/README.md) описывает HTTPS, регистрацию и интеграцию с PAL 0.1.3.

Лаунчер поставляется с публичным сертификатом AuraCraft. Для своего сервера замените адреса и сертификат при сборке. Закрытый ключ и пароль должны оставаться на сервере.

## Интерфейс

### Главная и запуск AuraCraft

![Запуск AuraCraft](docs/screenshots/home.jpg)

### Каталог Modrinth

![Моды Fabric с поиском и фильтрами](docs/screenshots/catalog.jpg)

### Страница мода с переводом и галереей

![Iris Shaders на русском языке](docs/screenshots/project.jpg)

### Управление файлами сборки

![Серверные и личные файлы](docs/screenshots/files.jpg)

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

`pnpm build` / `pnpm package` кладут установщик в `target/x86_64-pc-windows-msvc/release/bundle/nsis/AuraLauncher_1.11.2_x64-setup.exe` (при сборке через портативный `cargo-xwin`; при нативном тулчейне — `target/release/bundle/nsis/`).

Если `cargo-xwin` используется в окружении без MSVC, тесты собираются командой `cargo xwin test --workspace --no-run --target x86_64-pc-windows-msvc`; готовые test-exe из `target/x86_64-pc-windows-msvc/debug/` запускаются напрямую (запуск через wine-раннер cargo-xwin на Windows не работает).

В dev-режиме Vuetify подключается из исходников `vuetify/lib` (`optimizeDeps.exclude`), чтобы плагин `vuetifyCssOnly` из `apps/renderer/vite.config.ts` успевал подменить его SASS-импорты; production-сборка использует тот же плагин.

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

## Публикация автообновлений

Соберите EXE для Windows x64. В отдельном каталоге релиза сохраните его под именем `AuraLauncher-Windows-x64.exe`. Под учётной записью выпуска запустите `./scripts/sign-update.ps1 -Exe <путь-к-EXE>`. Опубликуйте этот файл и созданный рядом `AuraLauncher-update.json` в стабильном GitHub Release с тегом `vX.Y.Z`, совпадающим с версией приложения.

Закрытый ключ Ed25519 хранится вне проекта в профиле подписанта и защищён Windows DPAPI. В приложение включён только открытый ключ. Сохраняйте доступ к профилю подписанта. Новый независимый ключ не подходит для обновления ранее выпущенных версий.

## Лицензия

Проект распространяется по лицензии [MIT](LICENSE). © 2026 AuraCraft.
