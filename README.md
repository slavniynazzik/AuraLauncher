# AuraLauncher

[![Release](https://img.shields.io/github/v/release/slavniynazzik/AuraLauncher?label=release&color=e45a4f)](https://github.com/slavniynazzik/AuraLauncher/releases)
[![CI](https://github.com/slavniynazzik/AuraLauncher/actions/workflows/ci.yml/badge.svg)](https://github.com/slavniynazzik/AuraLauncher/actions/workflows/ci.yml)
[![Platform](https://img.shields.io/badge/platform-Windows%20x64-0078D6?logo=windows&logoColor=white)](#установка)
[![Tauri](https://img.shields.io/badge/Tauri-2.13-24C8DB?logo=tauri&logoColor=white)](https://tauri.app)
[![License](https://img.shields.io/github/license/slavniynazzik/AuraLauncher?color=34d399)](LICENSE)

**AuraLauncher** — лаунчер сервера AuraCraft для Windows x64. Он готовит Minecraft 26.3 с Fabric, загружает моды и ресурспаки и добавляет AuraCraft в список серверов. На главной видны новости, онлайн и игровая статистика.

**[Скачать для Windows x64](https://github.com/slavniynazzik/AuraLauncher/releases/download/v1.4.0/AuraLauncher-1.4.0-x64-portable.zip)** · [Релиз 1.4.0](https://github.com/slavniynazzik/AuraLauncher/releases/tag/v1.4.0) · [История изменений](CHANGELOG.md)

## Установка

1. Распакуйте ZIP в отдельную папку. Запустите `aura-launcher.exe`, оставив рядом `WebView2Loader.dll`.
2. Войдите в существующий аккаунт или попросите администратора добавить ваш ник в белый список и выдать код. Код действует 15 минут. Для регистрации нужен пароль от 10 до 128 символов.
3. Нажмите **Играть**. Лаунчер проверит файлы сборки, при необходимости загрузит Java 25 и подключится к AuraCraft.

Если после перезапуска сервера появилась форма входа, используйте прежние ник и пароль. Новый код не нужен. При недоступности API проверьте состояние сервера у администратора. Журнал запуска находится в разделе загрузок.

## Возможности

| Раздел | Что можно сделать |
| --- | --- |
| Новости | Читать статьи с Markdown, искать по тексту и фильтровать по категориям |
| Игра | Настроить память, выбрать Java и подключиться к сохранённому серверу |
| Вход | Получить одноразовое подтверждение PAL при запуске через «Играть» |
| Админка | Публиковать и редактировать новости, выдавать приглашения, управлять белым списком и следить за TPS и памятью |
| Проводник клиента | Добавлять, заменять и удалять моды и ресурспаки до 32 МБ |
| Проводник сервера | Просматривать вложенные папки плагинов и текстовые конфиги до 512 КБ без передачи этих файлов игрокам |

## Сервер AuraBridge

Игрокам нужен только лаунчер. Для работы админки требуется [AuraBridge 1.4.0](https://github.com/slavniynazzik/AuraLauncher/releases/download/v1.4.0/AuraBridge-1.4.0.jar) на Paper 26.3 с Java 25. Обновите плагин перед редактированием новостей. [Инструкция для администратора](server-plugin/README.md) описывает HTTPS, регистрацию и интеграцию с PAL 0.1.3.

Лаунчер поставляется с публичным сертификатом AuraCraft. Для своего сервера замените адреса и сертификат при сборке. Закрытый ключ и пароль должны оставаться на сервере.

## Интерфейс

Скриншоты предыдущей версии показывают общий вид приложения. В 1.4 изменились главная и админка.

| Главная | Профиль игрока |
| --- | --- |
| ![Главная](docs/screenshots/home.jpg) | ![Профиль игрока](docs/screenshots/profile.jpg) |
| **Админ-панель** | **Настройки** |
| ![Админ-панель](docs/screenshots/admin.jpg) | ![Настройки](docs/screenshots/settings.jpg) |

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

`pnpm build` / `pnpm package` кладут установщик в `target/x86_64-pc-windows-msvc/release/bundle/nsis/AuraLauncher_1.4.0_x64-setup.exe` (при сборке через портативный `cargo-xwin`; при нативном тулчейне — `target/release/bundle/nsis/`).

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

## Лицензия

Проект распространяется по лицензии [MIT](LICENSE). © 2026 AuraCraft.
