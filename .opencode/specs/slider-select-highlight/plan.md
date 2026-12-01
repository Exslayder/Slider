# Plan: выделение выбранного пункта — кольцо + стрелка

Опирается на `spec.md`. Меняются только `src/overlay.ts` и `src/overlay.css`.

## 1. Технический подход

**Удалить (`buildWheel`).** `defs` + `radialGradient#sglow` (190–197) целиком; `circle.sel-glow r=64` (199–208); переменную `selGlow` (43, 179, 208) и её `.on` в `setSelection` (318).

**Кольцо (`.sel-circle`).** Радиус от геометрии, без литерала 29 и без слова clamp:
`R = Math.max(20, Math.min(40, r0 - 20))`, `r0` из `geom` (`applyAppearance`, 296–303). Дефолт `deadZone = 52` → `R = 32`, при `r0 = 40` → `R = 20`.
`fill="none"`, `stroke-width: 2.5` только в CSS; один ореол `drop-shadow(0 0 4px color-mix(in srgb, var(--accent) 45%, transparent))`, второй убрать. Центр (0,0), внутри пусто.

**Стрелка (`g.sel-pointer`).** Структура: `g.sel-pointer` (единственный носитель `transform="rotate(...)"` из rAF, 444) → `g.sel-pointer-in` (CSS-появление) → `path`.
Геометрия с зазором до плитки и до `#hub-title`: `rm = (r0 + r1) / 2`;
`gap = rm - (icon / 2) * 1.1 * Math.SQRT2 - 2`; `R = Math.max(18, Math.min(40, r0 - 20, 33, gap - 9))` (пол 18, потолок 33); `tip = Math.min(R + 16, 40, gap)`; `base = Math.min(R + 3, tip - 6)`; полуширина 9; хвост 2.6 px у основания; координаты до 0.1px, старый `M 0 -46 …` убрать.
Потолок 40 user units жёсткий: `#hub-title` стоит на `top: 48px`, границы не расширяем; второй ограничитель — внутренний край плитки с учётом hover-скейла 1.10. `fill` — `acc`, `stroke: none`.

**CSS (85–115).** `.sel-circle`: `opacity: 0; transform-box: fill-box; transform-origin: center; transform: scale(0.82); stroke: var(--accent); stroke-width: 2.5`, transition по `opacity`/`transform`/`stroke`, без `filter`. `.sel-circle.on` → `opacity: 1; transform: scale(1)`.
`.sel-pointer`: `opacity: 0`, ореол ≤4px. `.sel-pointer-in`: `transform-box: fill-box; transform-origin: center; transform: scale(0.7)`.
Появление — только внешним классом: `.sel-pointer.on .sel-pointer-in { transform: scale(1) }` (`.on` ставится лишь на `g.sel-pointer`, 319; JS не менять). `.sel-glow`/`.sel-glow.on` удалить.

## 2. Анимация

- Показ/скрытие — только `transition` (`opacity` + `transform`, `var(--glow, 300ms)`, `cubic-bezier(.2,.8,.2,1)`): обратимо, прерывание не перезапускает.
- Порядок в `setSelection(idx, force = false)` буквально: `const prev = active; if (idx === prev && !force) return; active = idx; …`; `enter` у `g#wheel` — только при `prev < 0 && idx >= 0`. При `prev >= 0` стрелка крутится существующим rAF.
- `force` нужен для сброса: `renderWheel` (309) вызывает `setSelection(-1, true)`; путь `openMenu` → `renderWheel` (533, 566) получает полный сброс, иначе ранний выход оставит `has-sel` на `wheel` и `.show` на `#hub` со старым заголовком. `updateHover` (376–379) уже проверяет `idx !== active`.
- `enter` снимается по `animationend` либо таймером ~300 мс; `animation` живёт под `.has-sel.enter .sel-circle` / `.has-sel.enter .sel-pointer-in`.
- Доп. инициализации стрелки не нужно: `pointerAngle = 0` при открытии (536), `pointerLoop`/`pointerMul` не трогаем.

## 3. prefers-reduced-motion

`@media (prefers-reduced-motion: reduce)` в `overlay.css`: `transition-duration: 1ms` и `animation: none` для `.sel-circle`, `.sel-pointer`, `.sel-pointer-in`, `transform: none` для `.sel-circle`/`.sel-circle.on`, плюс `.has-sel.enter .sel-circle, .has-sel.enter .sel-pointer-in { animation: none }`. Verify — `npm run build`.

## 4. Риски

- **Перетирание transform**: CSS-`transform` на `g.sel-pointer` убьёт rotate → анимировать только `.sel-pointer-in`; у кольца `transform`-атрибута нет, но `transform-box: fill-box` обязателен.
- **Мигание при быстром hover**: показ/скрытие только transition; `enter` одноразовый; ранний выход только при совпадении `idx` (с `force` для сбросов).
- **Залипший `enter`**: `wheel.innerHTML = ""` (176, 484) не снимает классы с самого `wheel` → снимать `enter` и чистить таймер в `openMenu` (533–537) и `finish()` (458–488).
- **Утечки узлов**: после очистки `wheel` обнулять `selCircle`, `selPointer`; `defs/sglow` уходят с `wheel.innerHTML`.
- **Перехлёст**: `tip ≤ 40` и `tip ≤ gap = rm - (icon/2)*1.1*√2 - 2`, `R ≤ gap - 9`; крайний случай `r1 = 90, iconSize = 56` (r0 = 52, rm = 71, диагональ плитки 43.6) → `gap = 25.4`, `R = 18`, `tip = 25.4`.

## 5. Шаги и verify

1. `overlay.ts` — убрать пятно. `npx tsc --noEmit` + `Select-String -Path src\overlay.ts -Pattern 'sel-glow|sglow|selGlow'` пусто.
2. `overlay.ts` + `overlay.css` — кольцо. `npm run build` + `Select-String` по `src` (`sel-glow|sglow` пусто), `r: 29` нет, `stroke-width: 6`/`0 0 22px`/`0 0 9px` нет, `0 0 4px` есть.
3. `overlay.ts` + `overlay.css` — стрелка. `npm run build` + `sel-pointer-in` и `.sel-pointer.on .sel-pointer-in` есть, `M 0 -46` нет.
4. `overlay.ts` + `overlay.css` — `setSelection(idx, force)`, `prev`, `enter`, сброс в `openMenu`/`finish`. `npm run build` + `setSelection(-1, true)`, `prev < 0`, снятий `enter` ≥ 2.
5. `overlay.css` — reduced motion. `npm run build` + `prefers-reduced-motion` есть.
6. Ручной смоук: `#3ce0c8`/`#b28dff`, `r1` 90/260, `iconSize` 26/56, быстрое движение, снятие выбора, повторный вход.
7. Финал — `npm run build`.

Все команды — PowerShell (`Select-String`), без `grep`/`rg`. Новых тестов не добавляем.
