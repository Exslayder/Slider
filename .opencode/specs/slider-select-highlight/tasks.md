# Tasks: выделение выбранного пункта — кольцо + стрелка

Только `src/overlay.ts` и `src/overlay.css`; геометрия секторов, иконки, подписи, `src/settings.*`, `src/types.ts`, Rust — не трогать. Порядок T1→T5, после каждой задачи проект собирается. Проверки — PowerShell `Select-String`, без `grep`/`rg`.

## T1 — Удалить размытое пятно (`src/overlay.ts`)

- В `buildWheel` (190–208) убрать `defs` с `radialGradient#sglow` и `circle.sel-glow`, включая присваивание `selGlow`.
- Убрать `selGlow`: объявление (43), обнуление (179), `.on` в `setSelection` (318). В `setSelection` остаются `has-sel` у `g#wheel`, `.on` кольца и стрелки, `#hub`.
- После `wheel.innerHTML = ""` (176, 484) ссылок на удалённый узел не остаётся.
- Verify: `npx tsc --noEmit`; `Select-String -Path src\overlay.ts -Pattern 'sel-glow|sglow|selGlow'` — пусто (по CSS проверка в T2, правила ещё живут).
- Done when: ассерт пуст, tsc без ошибок, `setSelection` не упоминает пятно.
- [x] result: удалены `defs`/`radialGradient#sglow`, `circle.sel-glow`, объявление `selGlow`, обнуление в `buildWheel` и `.on` в `setSelection`; текстура не тронута. verify: tsc exit 0, Select-String пусто.

## T2 — Кольцо от геометрии (`src/overlay.ts`, `src/overlay.css`)

- Радиус: `R = Math.max(20, Math.min(40, r0 - 20))` от `geom.r0`, центр (0,0), `r: 29` убрать. Дефолт `deadZone = 52` → `R = 32`.
- Кольцо: `fill="none"`, толщина только в CSS.
- В CSS блок `.sel-circle`/`.sel-circle.on` (86–96): `stroke: var(--accent)`, `stroke-width: 2.5`, ровно один `drop-shadow(0 0 4px … 45% акцента)`, без второго `drop-shadow` и без transition по `filter`. Удалить `.sel-glow`/`.sel-glow.on` (98–105).
- `viewBox`/`overflow` не менять, внутренность кольца не заливать.
- Verify: `npm run build`; `Get-ChildItem src -Recurse -Include *.ts,*.css | Select-String -Pattern 'sel-glow|sglow'` — пусто; `Select-String -Path src\overlay.ts -Pattern 'r: 29'` — пусто; по CSS: `stroke-width: 6` нет, `0 0 22px` нет, `0 0 9px` нет, `0 0 4px` есть (ореолы у `.tile`/`#hub` — вне проверки).
- Done when: все ассерты проходят, сборка без новых предупреждений.
- [x] result: кольцо `R = Math.max(20, Math.min(40, r0 - 20))` от `geom.r0`, литерал `r: 29` убран, `fill="none"`; в CSS `.sel-circle` — `stroke: var(--accent)`, `stroke-width: 2.5`, один `drop-shadow(0 0 4px … 45%)` на `.on`, transition без `filter`; `.sel-glow`/`.sel-glow.on` удалены. verify: build exit 0, sel-glow|sglow = 0, r: 29 = 0, stroke-width: 6 / 0 0 22px / 0 0 9px = 0, 0 0 4px = 1.

## T3 — Стрелка: обёртка и форма (`src/overlay.ts`, `src/overlay.css`)

- `g.sel-pointer` — единственный носитель `transform="rotate(...)"` (rAF, 444); внутри `g.sel-pointer-in`, в нём `path`.
- Геометрия: `rm = (r0 + r1) / 2`; `gap = rm - (icon / 2) * 1.1 * Math.SQRT2 - 2` (зазор до плитки по диагонали); `R = Math.max(18, Math.min(40, r0 - 20, 33, gap - 9))` — пол 18, потолок 33; `tip = Math.min(R + 16, 40, gap)`; `base = Math.min(R + 3, tip - 6)`; полуширина 9; хвост 2.6 px у основания; координаты до 0.1px, старый `M 0 -46 L 10 -29 L -10 -29 Z` убрать. `fill` — `acc`, `stroke: none`.
- CSS: `.sel-pointer` — `opacity: 0` и ореол ≤4px; `.sel-pointer-in` — `transform-box: fill-box; transform-origin: center; transform: scale(0.7)`; появление `.sel-pointer.on .sel-pointer-in { transform: scale(1) }` (`.on` только на внешнем `g`, JS не менять). `pointerLoop`/`pointerMul` не трогать.
- Verify: `npm run build`; `Select-String -Path src\overlay.ts -Pattern 'sel-pointer-in|tip = Math.min'` — оба есть; `Select-String -Path src\overlay.css -Pattern '\.sel-pointer\.on \.sel-pointer-in'` — есть; `Select-String -Path src\overlay.ts -Pattern 'M 0 -46'` — пусто; `Select-String -Path src\overlay.css -Pattern '0 0 6px'` — пусто (ореол `.sel-pointer` ≤4px).
- Done when: ассерты проходят; `tip` ограничен 40 и зазором до плитки; при `r1 = 90, iconSize = 56` (r0 = 52, rm = 71, диагональ плитки с hover-скейлом 1.10 — 43.6) `gap = 25.4`, `R = 18`, `tip = 25.4`, перехлёста нет; сборка проходит.
- [x] result: `g.sel-pointer` остаётся носителем rotate, внутри `g.sel-pointer-in` с `path` (`M 0 -25.4 L 9 -19.4 L 0 -16.8 L -9 -19.4 Z` при r0=52/r1=90/icon=56), tip/base по формулам, `fill` акцент, `stroke: none`; в CSS `.sel-pointer` без `0 0 6px`, добавлены `.sel-pointer-in` и `.sel-pointer.on .sel-pointer-in`. verify: build exit 0, все Select-String ассерты как ожидалось (`M 0 -46` и `0 0 6px` — 0).

## T4 — Состояние и анимация (`src/overlay.ts`, `src/overlay.css`)

- Сигнатура `setSelection(idx: number, force = false)`, порядок буквально: `const prev = active; if (idx === prev && !force) return; active = idx; …`.
- `renderWheel` (309) вызывает `setSelection(-1, true)`; путь `openMenu` → `renderWheel` (533, 566) получает полный сброс. Без `force` остаются `has-sel` на `wheel` и `.show` на `#hub` со старым заголовком.
- `enter` на `g#wheel` — только при `prev < 0 && idx >= 0`; при `prev >= 0` не ставится. Доп. инициализация стрелки не нужна: `pointerAngle = 0` при открытии (536), `pointerLoop` доворачивает сам.
- Снятие `enter`: `animationend` (один раз) либо таймер ~300 мс; явно снимать класс и чистить таймер в `openMenu` (533–537) и `finish()` (458–488) — `wheel.innerHTML = ""` классы с самого `wheel` не снимает.
- CSS: показ/скрытие — `transition` (`opacity` + `transform`, `var(--glow, 300ms)`, `cubic-bezier(.2,.8,.2,1)`); `animation` ~260 мс только под `.has-sel.enter .sel-circle` / `.has-sel.enter .sel-pointer-in`.
- Verify: `npm run build`; `Select-String -Path src\overlay.ts -Pattern 'setSelection\(-1, true\)'` — есть; `-Pattern 'prev < 0'` — есть; `Select-String -Path src\overlay.ts -Pattern 'function finish' -Context 0,30` содержит `classList.remove("enter")`; то же для `Select-String -Path src\overlay.ts -Pattern 'function openMenu' -Context 0,30`; `Select-String -Path src\overlay.ts -Pattern 'clearTimeout'` — есть.
- Done when: ассерты проходят; rapid-hover не снимает `.on`; повторный выбор того же `idx` без анимации; после закрытия/открытия нет залипшего `enter`, `#hub` скрыт до выбора; сборка проходит.
- [x] result: `setSelection(idx, force = false)` с `const prev = active` и ранним выходом, `renderWheel` → `setSelection(-1, true)`; `enter` на `g#wheel` только при `prev < 0 && idx >= 0`, снятие через `animationend` (once) и таймер 300 мс, `clearEnter()` зовётся в `renderWheel`, `finish()` и `openMenu`; в CSS показ/скрытие на `transition` `opacity`/`transform` с `var(--glow, 300ms)` и `cubic-bezier(.2,.8,.2,1)`, `animation` 260 мс только под `.has-sel.enter .sel-circle` и `.has-sel.enter .sel-pointer-in`. verify: build exit 0, `setSelection(-1, true)` = 1, `prev < 0` = 1, `clearTimeout` = 2, `classList.remove("enter")` внутри `finish` (472) и `openMenu` (526).

## T5 — prefers-reduced-motion и финал (`src/overlay.css`)

- `@media (prefers-reduced-motion: reduce)`: `.sel-circle`, `.sel-pointer`, `.sel-pointer-in` — `transition-duration: 1ms` и `animation: none`; `.sel-circle` / `.sel-circle.on` — `transform: none` (без scale()); отдельное правило `.has-sel.enter .sel-circle, .has-sel.enter .sel-pointer-in { animation: none }` подавляет pop (специфичность выше правил входа).
- Смоук: `#3ce0c8` и `#b28dff`, `r1` 90/260, `iconSize` 26/56, снятие выбора, повторный вход, быстрый проход по кругу.
- Verify: `npm run build`; `Select-String -Path src\overlay.css -Pattern 'prefers-reduced-motion'` — есть.
- Done when: медиазапрос перекрывает `transition` и `animation` только у трёх селекторов; при системной настройке появление мгновенное; в диффе только `src/overlay.ts` и `src/overlay.css`, пятна нет, кольцо тонкое, стрелка снаружи и не задевает `#hub-title`; сборка без новых предупреждений.
- [x] result: в `overlay.css` добавлен `@media (prefers-reduced-motion: reduce)` ровно для `.sel-circle`, `.sel-pointer`, `.sel-pointer-in` (`transition-duration: 1ms; animation: none`), строки 154–166 (плюс `transform: none` для `.sel-circle`); в `openMenu` убрана дублирующая пара `clearEnter()` + `wheel.classList.remove("enter")` (осталась одна). verify: build exit 0, `prefers-reduced-motion` = 1 (строка 154), `sel-glow|sglow|stroke-width: 6|0 0 22px|0 0 9px` = 0.

## Сводка

| id | файлы | verify | зависит от |
|----|-------|--------|-----------|
| T1 | `src/overlay.ts` | `npx tsc --noEmit`; `sel-glow\|sglow\|selGlow` в `overlay.ts` пусто | — |
| T2 | `src/overlay.ts`, `src/overlay.css` | `npm run build`; `sel-glow`/`sglow` по `src` пусто, `r: 29` нет, `stroke-width: 6`/`0 0 22px`/`0 0 9px` нет, `0 0 4px` есть | T1 |
| T3 | `src/overlay.ts`, `src/overlay.css` | `npm run build`; `sel-pointer-in` и `.sel-pointer.on .sel-pointer-in` есть, `M 0 -46` нет | T2 |
| T4 | `src/overlay.ts`, `src/overlay.css` | `npm run build`; `setSelection(-1, true)`, `prev < 0`, снятий `enter` ≥ 2 | T3 |
| T5 | `src/overlay.css` | `npm run build`; `prefers-reduced-motion` есть | T4 |
