<p align="center">
  <img src="src-tauri/icons/128x128.png" width="88" height="88" alt="Slider">
</p>

<h1 align="center">Slider</h1>

<p align="center">
  Круговое меню для Windows: удержите кнопку — приложения, папки и ссылки под курсором.
  <br>
  <sub>Radial menu for Windows — hold a button, pick an app, folder or link.</sub>
</p>

<p align="center">
  <a href="https://github.com/Exslayder/Slider/releases/latest"><img src="https://img.shields.io/github/v/release/Exslayder/Slider?style=flat-square&amp;label=release" alt="Release"></a>
  <a href="https://github.com/Exslayder/Slider/releases"><img src="https://img.shields.io/github/downloads/Exslayder/Slider/total?style=flat-square" alt="Downloads"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?style=flat-square" alt="Windows 10/11">
  <img src="https://img.shields.io/badge/Tauri%202-Rust-24C8DB?style=flat-square" alt="Tauri 2 + Rust">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-3ce0c8?style=flat-square" alt="MIT"></a>
</p>

<p align="center">
  <a href="https://github.com/Exslayder/Slider/releases/latest"><img src="https://img.shields.io/badge/Download-installer-3ce0c8?style=for-the-badge&amp;logo=windows&amp;logoColor=06110f" alt="Download installer"></a>
</p>

<p align="center">
  <img src="docs/screenshots/menu.png" alt="Круговое меню Slider: кольцо из иконок и подпись выбранного сектора" width="780">
</p>

Вдохновлено аддоном **Opie** для World of Warcraft: только иконки, плавающие по кругу; выбранная подсвечивается, а в центре появляется её иконка с подписью.

Держите правую кнопку мыши (или любую другую кнопку/клавишу) — в точке курсора раскрывается кольцо с секторами. Ведёте курсор к сектору и отпускаете кнопку — действие выполняется. Отпустили в центре — отмена.

## Возможности

- Кольцо из плиток-иконок, как в OPie: без секторов и панелей, в центре толстое акцентное кольцо с указателем, который плавно доворачивается к курсору.
- Наведение: иконка чуть увеличивается, рядом появляется название. Никаких «прыжков».
- До 12 секторов. По умолчанию кольцо пустое.
- Действия: запуск приложения, открытие файла/папки/URL, системные URI (`ms-settings:`, `ms-screenclip:`).
- Своя иконка для любого сектора: PNG, ICO, SVG, JPG, WEBP, GIF или BMP.
- Триггер: любая кнопка мыши (ЛКМ/ПКМ/СКМ/X1/X2) или любая клавиша.
- Короткий клик работает как обычно: нажатие перехватывается и «переигрывается» в приложение.
- Повторный выбор уже открытой программы поднимает её окно, а не запускает вторую копию.
- Отключение в полноэкранных приложениях и играх — в окне и в безрамочном фуллскрине.
- Настройки: радиус кольца, мёртвая зона, размер иконок, время раскрытия, скорость указателя, масштаб кольца, иконка и подпись в центре, акцентный цвет.
- Автозапуск, трей, RU/EN, проверка обновлений с GitHub.

## Настройки

Четыре раздела: **Общие** — триггер и поведение, **Кольцо** — секторы и их действия, **Вид** — акцент и геометрия, **О программе** — версия, обновления и сброс.

<p align="center">
  <img src="docs/screenshots/settings.png" alt="Настройки Slider: редактор секторов кольца" width="780">
</p>

## Установка

1. Скачайте `Slider_<версия>_x64-setup.exe` со страницы [Releases](https://github.com/Exslayder/Slider/releases/latest).
2. Запустите установщик. Он ставит приложение для текущего пользователя — права администратора не нужны.
3. Подписи кода нет, поэтому SmartScreen может предупредить: «Подробнее» → «Выполнить в любом случае».
4. Приложение запускается и остаётся в трее, окно настроек не открывается. Левый клик по иконке в трее — настройки, правый — меню (настройки / открыть меню / выход).

## Обновления

- Настройки → **О программе** → **Обновления**. Проверка идёт по релизам GitHub и запускается автоматически при открытии настроек.
- Если вышла новая версия, кнопка **Обновить** скачивает и запускает установщик; прогресс показывается плашкой в правом нижнем углу.
- Портативная сборка (`npm run exe`, файл `build\Slider.exe`) не может обновить себя установщиком: для неё кнопка ведёт на страницу релизов.

## Где что лежит

| Данные | Путь |
|---|---|
| Программа (установщик) | `%LOCALAPPDATA%\Slider` |
| Конфиг | `%APPDATA%\Slider\config.json` |
| Резервная копия конфига | `%APPDATA%\Slider\config.json.bak` |
| Лог | `%APPDATA%\Slider\slider.log` — ротация в `slider.log.1` после 512 КБ |
| Автозапуск (если включён) | `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, значение `Slider` |

## Удаление

1. Выход из трея.
2. Параметры Windows → Приложения → Установленные приложения → Slider → Удалить (или `%LOCALAPPDATA%\Slider\uninstall.exe`).
3. Удалить `%APPDATA%\Slider`, если конфиг и лог больше не нужны.
4. Если включали автозапуск, ключ удаляется сам при выключении тумблера. Вручную:

```powershell
reg delete "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v Slider /f
```

## Почему в играх меню не мешает

Логика проверена на WoW и других играх:

- Смотрится **корневое окно на переднем плане** и его **клиентская область**.
- Окно должно быть видимым, не свёрнутым, не скрытым DWM (cloaked) и находиться на том же мониторе, где курсор.
- Клиентская область окна должна покрывать весь монитор (±1 px).
- Поэтому **обычное maximized-окно с заголовком не считается фуллскрином**, а WoW «Windowed (Fullscreen)» — это maximized-окно без рамки, чья клиентская область занимает монитор целиком, — считается.
- `SHQueryUserNotificationState` **игнорируется**: `QUNS_BUSY` врёт на windowed-играх.
- Учитываются оболочки Alt+Tab и Task View: если игра была в фуллскрине, меню не появится, пока не покажется реальное окно или рабочий стол.
- Проверка привязана к монитору курсора: игра на другом мониторе не блокирует меню.
- В фуллскрине хук вообще не перехватывает кнопку: игра получает нажатие без задержек, меню не появляется.

Проверка: `Slider.exe --fsreport` пишет в лог `fullscreen=true/false`, класс окна, client rect и монитор.

## Пустое кольцо

Если в слотах нет ни одного действия, меню не открывается вообще: оверлей не показывается и курсор не перехватывается. В настройках при этом висит подсказка «Добавьте хотя бы один сектор с путём — иначе меню не откроется».

## Диагностика

```powershell
Slider.exe --fsreport   # записать в slider.log состояние детекта фуллскрина
Slider.exe --demo       # открыть меню и навести на сектор (проверка анимации)
```

В `slider.log` каждое действие из меню пишется одной строкой: `action focus` — окно уже было и его подняли, `action launch` — запустили, `action wait` / `action ready` — ожидание окна после запуска.

## Разработка

```powershell
npm install
npm run tauri dev    # приложение целиком: Vite-сервер + окно настроек
npm run dev          # только Vite-сервер (без Tauri, для вёрстки)
npm run build        # только фронтенд: tsc + vite -> dist
npm run exe          # локальная портативная сборка -> build\Slider.exe
npm run tauri build  # установщик NSIS -> src-tauri\target\release\bundle\nsis
```

Стек: Tauri 2 (Rust + WebView2), SVG-кольцо, низкоуровневые хуки `WH_MOUSE_LL` / `WH_KEYBOARD_LL`.

## Сборка релиза

Релиз собирается на GitHub Actions (`.github/workflows/release.yml`) и содержит **только установщик**:

1. Поднимите версию в `package.json`, `src-tauri/tauri.conf.json` и `src-tauri/Cargo.toml` — они должны совпадать.
2. В настройках репозитория добавьте секреты:
   - `TAURI_SIGNING_PRIVATE_KEY` — содержимое `.tauri-keys/slider.key`;
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` — пароль из `.tauri-keys/password.txt`.
3. Поставьте тег и запушьте его:

```powershell
git tag v1.0.0
git push origin v1.0.0
```

Workflow соберёт `Slider_<версия>_x64-setup.exe`, подпишет обновление и опубликует релиз вместе с `latest.json`, по которому приложение проверяет обновления. Портативная версия на GitHub не выкладывается.

Локально установщик собирается с теми же переменными окружения:

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = (Resolve-Path .tauri-keys\slider.key).Path
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = (Get-Content .tauri-keys\password.txt -Raw).Trim()
npm run tauri build
```

Ключи подписи лежат в `.tauri-keys/` и в git не попадают. Потеря ключа или пароля означает, что обновления перестанут устанавливаться: их придётся перевыпустить и обновить публичный ключ в `tauri.conf.json`.

## Ограничения

- Античиты, блокирующие низкоуровневые хуки, не дадут меню открыться в игре — это ограничение метода.
- Прозрачное окно поверх эксклюзивного фуллскрина не рисуется, поэтому там меню и отключено.
- Подпись кода отсутствует: SmartScreen может показать предупреждение при установке.

## Лицензия

Проект распространяется по лицензии [MIT](LICENSE).
