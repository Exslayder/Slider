# Plan: постоянный серый круг и стрелка в меню

Slug: `overlay-ring-arrow-persist`. Источник — `spec.md` (FR1–FR6).
Допустимые файлы: `src/overlay.css`; `src/overlay.ts:276` — только как fallback, если CSS не перекроет атрибут (по анализу CSS перекрывает, fallback не нужен). Rust, конфиг, `default_config.json`, `types.ts`, `package.json`, `setSelection()` — вне правок.
## Решения
**a) opacity.** `.sel-circle` (89) и `.sel-pointer` (105): `opacity: 0` → `1` — единственное, что создаёт скрытость. Масштабы: `.sel-circle` база `scale(0.92)` → `.on` `scale(1)`; `.sel-pointer-in` база `scale(0.7)` и `.on` `scale(1)` не меняются (см. g). Reduced-motion (154–178) не трогаем. Из `@keyframes sel-ring-pop` (126–135) убрать `opacity`, иначе первое наведение мигнёт в невидимость.
**b) Цвет.** `:root` (1–7) — `--sel-idle: rgba(240, 245, 250, 0.55);`. `.sel-circle` — `stroke: var(--sel-idle)`, `.sel-circle.on` — `stroke: var(--accent)`. Путь: `.sel-pointer-in path { fill: var(--sel-idle) }`, `.sel-pointer.on .sel-pointer-in path { fill: var(--accent) }`.
**c) Presentation-атрибут.** `fill="<accent>"` (`overlay.ts:276`) по CSS-спецификации разворачивается в author-origin правило специфичности (0,0,0), размещаемое в начале списка авторских таблиц. Классовое правило `.sel-pointer-in path` — специфичность (0,1,1), стоит после и побеждает: CSS перекрывает атрибут, правка JS не нужна. Важно: будь это inline `style="fill:..."`, он выиграл бы у классового правила и fallback стал бы обязателен. `overlay.ts` не трогаем — `applyAppearance()` (298) обновляет `--accent`, CSS подхватывает.
**d) drop-shadow.** `.sel-circle` база `filter: none`; у `.sel-pointer` базовый акцентный `drop-shadow` (107) убрать, оставить только в `.sel-pointer.on`.
**e) Transition — на том элементе, который красится, не на `g.sel-pointer`:**
- `.sel-circle` (86–96), само правило кольца: в `transition` добавить `stroke var(--hover, 90ms) ease` и `filter var(--hover, 90ms) ease`;
- `.sel-pointer` (104–108): `transition` = `opacity` + `filter var(--hover, 90ms) ease`;
- `.sel-pointer-in path` (новое правило пути): `transition: fill var(--hover, 90ms) ease` внутри самого правила; на `g.sel-pointer` `fill`/`transition: fill` не объявлять — `fill` анимируется только у `path`;
- `.sel-pointer.on .sel-pointer-in path` — только `fill`, без `transition`.
**f) Смена акцента при открытом меню (по факту).** `listen("config-changed")` (`overlay.ts:631-647`): `applyAppearance()` (inline `--accent`) → `wheel.style.display="none"` → `renderWheel()` (`buildWheel()` + `setSelection(-1, true)`) → `active = -1`, `.on` снят → форс-reflow → `display=""` → `updateHover()`. Итог: колесо пересобирается, серое состояние видно сразу; `.enter` снят `clearEnter()`, поэтому pop при пересборке не играет, но сыграет на ближайшем следующем наведении (`prev = -1`). Ожидаемо, не регрессия.
**g) Размер серой стрелки.** База `.sel-pointer-in` `scale(0.7)` (113) и `@keyframes sel-pointer-pop` (137–144) не меняются: 0.7 → 1 — это существующая анимация наведения, которую по требованию пользователя трогать нельзя. Видимая серая стрелка меньше акцентной — принятое поведение, т.к. это существующая анимация наведения.
## Шаги
1. `overlay.css:1-7` — добавить `--sel-idle`.
2. `overlay.css:86-102` — `.sel-circle`: `opacity: 1`, `stroke: var(--sel-idle)`, `filter: none`, в `transition` + `stroke`/`filter` (e); в `.sel-circle.on` первой строкой `stroke: var(--accent)`; `opacity: 1` в `.sel-circle.on` (строки 98–102) уже есть — оставить без изменений; после перевода базы в `opacity: 1` оно избыточно, но безвредно и не удаляется.
3. `overlay.css:104-123` — `.sel-pointer`: `opacity: 1`, удалить базовый `drop-shadow` (107), в `transition` + `filter`; в `.sel-pointer.on` акцентный `filter`.
4. `overlay.css:113` — `.sel-pointer-in`: `transform: scale(0.7)` оставить как есть; `@keyframes sel-pointer-pop` (137–144) не менять. База `scale(0.7)` и keyframes не меняются; видимая серая стрелка меньше акцентной — принятое поведение, т.к. это существующая анимация наведения.
5. После строки 123 — два правила из (b): путь с `fill: var(--sel-idle)` и `transition: fill ...`, плюс `.sel-pointer.on .sel-pointer-in path { fill: var(--accent) }`.
6. `overlay.css:126-135` — убрать `opacity` из `from`/`to` `sel-ring-pop`.
7. `overlay.css:146-178` — только чтение: `.has-sel.enter` и reduced-motion не меняем.
## Состояния
- Открыто без наведения: `active = -1` → кольцо и стрелка видимы, серые, без ореола; hub и `has-sel` скрыты.
- Наведение: `.on` → `stroke`/`fill` уходят в `--accent` за 90ms, ореол, `scale(1)`, pop один раз.
- Ярлык → ярлык: `prev >= 0`, `.enter` не переигрывается, мигания в серый нет.
- Мёртвая зона: `setSelection(-1)` → снова серое, но видимое; hub и `has-sel` скрыты.
- `config-changed` при открытом меню: см. (f) — пересборка, серое видно, pop на следующем наведении.
- Догрузка иконки при открытом меню (`overlay.ts:164-167`): асинхронный `renderWheel()` → `setSelection(-1, true)` → `active = -1`, кольцо/стрелка посреди hover становятся видимыми серыми. Известное ожидаемое поведение — принимаем, не чиним.
- Закрытие: `wheel.innerHTML = ""`; переоткрытие — серый старт.
## Verify
`npm run build` (`tsc --noEmit && vite build`) проверяет только синтаксис и типы; визуал он НЕ подтверждает — визуальный чек ручной и обязательный. Окно: `npm run tauri dev` работает, т.к. `package.json` содержит `"tauri": "tauri"` и npm передаёт `dev` аргументом (`dev` — это vite; отдельного `tauri dev`-скрипта нет, но запуск через `npm run tauri dev` валиден). Ручной чек-лист — §6 spec и «Итоговая проверка» в `tasks.md`.
## Вне скоупа / Риски
Вне скоупа: `setSelection()`, `has-sel`, `.enter`, геометрия и R, Rust/IPC, конфиг, цвета ярлыков, тумблеры.
R1: базовая бирюза от `drop-shadow` — шаг 3. R2: атрибут перебьёт CSS — шаг 5, fallback `overlay.ts:276`. R3: мигание на pop — шаг 6. R4: серая стрелка меньше акцентной — принято (g), правок нет.
Откат: `git checkout -- src/overlay.css`.
