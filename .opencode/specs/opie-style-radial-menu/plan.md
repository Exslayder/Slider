# Plan — анимация радиального меню как в OPie

## Решение в целом
Кольцо рендерится в SVG (`overlay.html:11-18`, `src/overlay.ts`), CSS-каскад живёт в `src/overlay.css:84-129`. Формулы OPie (`cos(65°·d)`, разлёт по касательной, лимит шага масштаба за кадр) не выражаются CSS-кривыми — анимация переносится в один RAF-цикл в `src/overlay.ts` и применяется кадром, CSS остаётся для статики и переходов плиток. Новых полей конфига нет: `zoomMs` = `XTZoomTime`, `pointerSpeed` = прямой множитель 0.4…3, `deadZone` = радиус отмены. Воспроизводим **7** характеристик; `fastOpen` — в «Вне области» спеки.

## Слой 1. Конфиг и типы — без изменений схемы
Файлы: `src/types.ts`, `src/settings.ts`, `src-tauri/default_config.json` — **не меняются**.
В `src/overlay.ts` рядом с `TAU`: `animDurMs()` = clamp(`appearance.zoomMs`, 100…600), `pointerMul()` = clamp(`appearance.pointerSpeed`, 0.4…3), `SCALE_STEP_CAP = 1/60` (`XTScaleSpeed=0`, `OneRingIndication.lua:89-92`); использовать их в `applyAppearance` (231-242).
Проверка: `npx tsc --noEmit` + наличие трёх символов.

## Слой 2. Движок анимации и раскрытие (характеристика 1)
Файл: `src/overlay.ts`, `src/overlay.css`.
1. `anim = { phase, eleft, dur }`, `animLoop(ts)` (`dt ≤ 50 мс`, `d = max(0, eleft/dur)`).
2. `applyRingFrame(d)`: open → `stage.style.transform = scale(${1/Math.max(0.2, Math.cos(65*(Math.PI/180)*d))})`, `stage.style.opacity = 1-d`; при `d === 0` → `phase="idle"`.
3. Видимость после снятия `stage.classList.add("open")` (`overlay.ts:476-481`): в `overlay.css` сразу (эта задача) удаляем блок `.node > .node { opacity: 0; scale: .55 }` (89-98) и `#stage.open .node > .node` (100-104), снимаем `transition: opacity 0.2s` у `#stage` (29-31) и `transition` у `.ico` (69-82), ставим `#stage { opacity: 1 }`, `.ico { opacity: 1; transform: none }`, удаляем `#stage.open .ico` (79-82).
4. `pointerLoop` стартует из `animLoop` на первом кадре фазы `idle` (`if (!pointerRaf) pointerRaf = requestAnimationFrame(pointerLoop)`), а не из `classList`-колбэка.
5. Убрать запись `--delay/--dur/--tx/--ty` и `transitionDelay/transitionDuration` (155-159, 179-180).
Проверка: `[regex]::Matches` по `function animLoop`, `1 ?/ ?Math.max(0.2`, `pointerLoop` (≥2) в `src\overlay.ts`, отсутствие `#stage.open .node > .node` и `transition: opacity 0.2s` в `overlay.css` + `npx tsc --noEmit`.

## Слой 3. Визуал CSS (характеристики 1, 2, 5)
Файл: `src/overlay.css`.
Убрать остатки каскада: `#stage.closing { ... }` (37-40), `#stage.closing .node > .node { opacity: 0; transform: scale(0.88); ... }` (122-129), `.slot.on .node > .node { scale(1.05) }` (114-116), `transition: transform ...` на `.node` (107-112) — transition остаётся только на `.tile`. Блок `.node > .node` (89-104) снимается в Слое 2/T2, здесь только финальные свойства.
Добавить: в уже существующий блок `#stage` (после T2 там `opacity: 1`) **точечно** дописать `transition: none; will-change: transform, opacity`, не переписывая блок; `--glow: 300ms` для `.sel-circle`/`.sel-glow`/`.sel-pointer` (144-167), `.sel-glow.on { opacity: 1 }` остаётся как есть (амплитуда 1.0).
Проверка: `[regex]::Matches` — `--glow: 300ms` ≥1, `will-change` ≥1, вхождений `#stage.closing` / `scale(1.05)` / `transition: transform var` 0.

## Слой 4. Угол курсора и подсветка сектора (характеристики 3, 4)
Файл: `src/overlay.ts` — `pointerLoop` (321-345), `hoverIndex`/`updateHover` (302-319), `buildWheel` (100-212).
`pointerLoop`: три ветки `arate` OPie с градусным синусом `Math.sin(x*Math.PI/180)`; шаг `= arate*dt*pointerMul()`; снап при `adiff ≤ step`.
Подсветка: `curScale: number[]`; `astep = 360/count`, `mmul = count > 5 ? count/6 : 1.25`, отклонение `adiff = min((astep*(i-1)-cangle) % 360, (cangle-astep*(i-1)) % 360)`; `adiff ≤ astep/2` → `1.10`, `adiff ≤ astep*mmul` → линейно к `1.0`, вне зоны `0.95`, при `active === -1` все `0.95`; шаг `±SCALE_STEP_CAP` за кадр; писать в **внутренний** `meta[i].el` → `querySelector(".node > .node")`, иначе затрётся `translate(...)` внешнего `g.node` (`overlay.ts:151-154`).
Проверка: `[regex]::Matches` по `.node > .node`, `SCALE_STEP_CAP` (≥2), `0.95`, `1.10`, отсутствие `scale(1.05)` в `overlay.css`.

## Слой 5. Центр: иконка, подпись, свечение (характеристика 5)
Файл: `src/overlay.ts` `setSelection`/`updateHub` (251-289) + `src/overlay.css` (`.sel-glow`, 150-157).
Переключение классов `.on` в `setSelection` остаётся, длительность берётся из `--glow: 300ms` (было 90 мс): `opacity 0→1` и `1→0` за 300 мс.
Проверка: критерий 5 спеки, `getComputedStyle(selGlow).opacity` в крайних точках.

## Слой 6. Интеграция с местами вызова (характеристики 2, 6, 7)
Файл: `src/overlay.ts`.
`openMenu` (409-485): выставить `dur = animDurMs()`, `phase="open"`, сразу применить кадр `d=1`, запустить `animLoop`; `classList.add("open")` не используется.
`closeMenu(run)` (347-407): **обе** ветки → `phase="close"`, `eleft = animDurMs()`, `finish()` из `animLoop`; в ветке `run` сначала `invoke("execute_action")` (350-353); `--delay/--dur`-каскад (394-406) и `stage.style.transition = "none"` (388-390) удаляются.
Листенеры (487-503) не меняются.
Проверка: `Select-String` — `--delay/--dur` 0 вхождений, `1.75 - 0.75` присутствует.

## Матрица покрытия «характеристика → слой → задача»
| # | Слой | Задача |
|---|---|---|
| 1 зум-ин | Слой 2, 3 | T2 (+T4: финальные CSS-свойства) |
| 2 зум-аут + разлёт | Слой 2, 3, 6 | T3 (+T4) |
| 3 указатель | Слой 4 | T5 |
| 4 подсветка сектора | Слой 4 | T6 |
| 5 центр/свечение | Слой 3, 5 | T4 |
| 6 отмена | Слой 6 | T3 |
| 7 подтверждение | Слой 6 | T3 |
Сборка и артефакт: T8; уборка следов и фронтенд-сборка: T7.

## Порядок сборки и обновление release\Slider.exe
```powershell
npm run build; npx tauri build --no-bundle
Copy-Item src-tauri\target\release\slider.exe release\Slider.exe -Force
Get-Item release\Slider.exe | Select-Object LastWriteTime,Length
```
Проверка: `LastWriteTime` не старше `src-tauri\target\release\slider.exe`, размер > 4 000 000, `release\Slider.exe --demo` (`README.md:68`). NSIS опционально: `npx tauri build` → `src-tauri\target\release\bundle\nsis\` (`README.md:75-79`).

## Риски и откат
- **Конфликт с CSS-закрытием ≤180 мс** (`overlay.css:124-129`, `overlay.ts:396-406`): вычищаем `--delay/--dur` и `.closing` одной задачей T3; остаточный `transition` на `.node` снимает T4 — иначе он перебает JS-масштаб.
- **Затирание `translate` внешнего узла**: масштаб сектора только во внутренний `.node > .node` (T6), внешний `g.node` держит SVG `transform` (151-154).
- **Пропажа иконок после снятия `classList.open`**: компенсируется в T2 (`#stage { opacity: 1 }`, `.ico` видим, `pointerLoop` из `animLoop`); откат — вернуть `classList.add("open")` при сохранении `stage.style.opacity`.
- **Просадка FPS**: `will-change`, `dt` clamp, запись только изменившимся узлам.
- Откат целиком без git-команд (запрещены спекой): перед стартом `Copy-Item src\overlay.ts src\overlay.ts.bak; Copy-Item src\overlay.css src\overlay.css.bak`; восстановление — `Copy-Item src\overlay.ts.bak src\overlay.ts -Force; Copy-Item src\overlay.css.bak src\overlay.css -Force`.

## Решённые вопросы (сняты)
1. Закрытие: зум-аут 300 мс применяется **и** для `run`, **и** для `dismiss`; спека различает их в п.2 (анимация) и п.7 (порядок вызова действия) — противоречия нет.
2. `pointerSpeed`: единая семантика — прямой множитель `clamp(pointerSpeed, 0.4, 3)` в спеке п.3, Слое 1/4 и T1/T5; шкала OPie `2^k` не используется, вопрос закрыт.
3. `fastOpen`: вынесен в «Вне области» спеки, в плане и задачах не реализуется.

## Открытые вопросы
Нет.
