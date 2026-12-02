# Tasks: постоянный серый круг и стрелка в меню

Slug: `overlay-ring-arrow-persist`. Источник — `spec.md` (FR1–FR6), `plan.md` (шаги 1–7).
Допустимые файлы: `src/overlay.css`; `src/overlay.ts:276` — только как fallback, если CSS не перекроет атрибут (по анализу CSS перекрывает, fallback не нужен). Порядок задач обязателен: каждая — рабочий инкремент. `npm run build` (`tsc --noEmit && vite build`) проверяет только синтаксис/типы; визуальный чек ручной и обязательный, окно — `npm run tauri dev` (работает: в `package.json` есть `"tauri": "tauri"`, npm передаёт `dev` аргументом).
## T1 — Переменная нейтрального цвета `--sel-idle`
Файлы: `src/overlay.css:1-7` (`:root`).
Шаги: 1) после `--glow: 300ms;` (строка 6) добавить `--sel-idle: rgba(240, 245, 250, 0.55);` с комментарием `/* Idle center color while the menu is open. */`. 2) Больше ничего не менять.
verify: в `F:\Python\tools\ai\opencode\slider` → `(Select-String -Path src\overlay.css -Pattern '--sel-idle').Count ; npm run build ; $LASTEXITCODE` — число `1`, exit 0 (только про типы). Визуально: меню как до правки.
result: добавлена `--sel-idle: rgba(240, 245, 250, 0.55);` с комментарием после `--glow`. Count=1, build exit 0.
## T2 — Кольцо: видимое серое в базе, акцент и ореол только в `.on`
Файлы: `src/overlay.css:86-102`.
Шаги: 1) в `.sel-circle`: `stroke: var(--accent);` → `stroke: var(--sel-idle);`, `opacity: 0;` → `opacity: 1;`, добавить `filter: none;`.
2) в `transition` правила `.sel-circle` (86–96, само правило кольца) дописать `stroke var(--hover, 90ms) ease,` и `filter var(--hover, 90ms) ease` — существующие `opacity`/`transform` сохранить. Transition объявляется здесь, а не в `.on`.
3) в `.sel-circle.on` (98–102) добавить первой строкой `stroke: var(--accent);`; существующие `transform: scale(1)` и акцентный `filter: drop-shadow(...)` оставить; `opacity: 1` в `.sel-circle.on` (строки 98–102) уже есть — оставить без изменений; после перевода базы в `opacity: 1` оно избыточно, но безвредно и не удаляется.
4) `overlay.ts` и `setSelection()` не трогать.
verify: `npm run build` → exit 0; затем `npm run tauri dev`: меню без наведения — кольцо видно сразу, светло-серое `rgba(240,245,250,.55)`, без бирюзового ореола; наведение — цвет акцента + ореол; мёртвая зона — снова серое и видимое, переход 90ms без мигания.
result: `.sel-circle`: `stroke: var(--sel-idle)`, `opacity: 1`, `filter: none`, в `transition` добавлены `stroke`/`filter var(--hover, 90ms) ease`; `.sel-circle.on`: добавлен `stroke: var(--accent)`, `opacity: 1`, `transform: scale(1)`, акцентный `filter` сохранены. `overlay.ts` не тронут. build exit 0. Визуальные три проверки (открытие / hover / мёртвая зона) — ручные, не выполнялись.
## T3 — Стрелка: серая в базе, акцент в `.on`, `fill` и его transition на `path`
Файлы: `src/overlay.css:104-123` (+ два новых правила после строки 123).
Шаги: 1) в `.sel-pointer` (104–108): `opacity: 0;` → `opacity: 1;`; удалить строку 107 `filter: drop-shadow(0 0 4px color-mix(in srgb, var(--accent) 45%, transparent));`.
2) в `transition` правила `.sel-pointer` дописать `filter var(--hover, 90ms) ease` (там же остаётся `opacity`). `transition: fill` на `g.sel-pointer` НЕ добавлять — `fill` анимируется только у `path`.
3) в `.sel-pointer.on` (117–119) добавить `filter: drop-shadow(0 0 4px color-mix(in srgb, var(--accent) 45%, transparent));` (строку `opacity: 1;` оставить).
4) `.sel-pointer-in` (110–115) и `@keyframes sel-pointer-pop` (137–144) не менять: база `transform: scale(0.7);` остаётся, `.sel-pointer.on .sel-pointer-in` остаётся `scale(1)`. База `scale(0.7)` и keyframes не меняются; видимая серая стрелка меньше акцентной — принятое поведение, т.к. это существующая анимация наведения.
5) после `.sel-pointer.on .sel-pointer-in { ... }` (123) добавить ровно два правила: `.sel-pointer-in path { fill: var(--sel-idle); transition: fill var(--hover, 90ms) ease; }` и `.sel-pointer.on .sel-pointer-in path { fill: var(--accent); }` — transition для `fill` живёт в правиле пути.
6) `overlay.ts` не менять.
verify: `npm run build` → exit 0; в `npm run tauri dev`: без наведения стрелка видна, серая, меньше акцентного размера (база `scale(0.7)` — существующая анимация наведения, ожидаемо); наведение — цвет ровно `var(--accent)` (как кольцо), прошлый цвет не залипает; мёртвая зона — снова серая; смена акцента в настройках при открытом меню — колесо пересобирается, серое состояние видно, `.enter`-pop на следующем наведении ожидаем, не регрессия.
result: `.sel-pointer` (110-114): `opacity: 1`, удалён акцентный `filter`, в `transition` добавлен `filter var(--hover, 90ms) ease`; `.sel-pointer.on` (122-125): добавлен `filter: drop-shadow(...)`, `opacity: 1` сохранён; после `.sel-pointer.on .sel-pointer-in` добавлены `.sel-pointer-in path { fill: var(--sel-idle); transition: fill var(--hover, 90ms) ease; }` и `.sel-pointer.on .sel-pointer-in path { fill: var(--accent); }`. `.sel-pointer-in` (база `scale(0.7)`) и `@keyframes sel-pointer-pop` не тронуты. `overlay.ts` не менялся. build exit 0. Ручные визуальные чеки не выполнялись.
## T4 — Убрать `opacity` из `@keyframes sel-ring-pop`, проверить `enter`/reduced-motion
Файлы: `src/overlay.css:126-135`; чтение `src/overlay.css:146-178`.
Шаги: 1) в `@keyframes sel-ring-pop` удалить `opacity: 0;` из `from` и `opacity: 1;` из `to` — остаются `from { transform: scale(0.86); }` и `to { transform: scale(1); }`.
2) `@keyframes sel-pointer-pop` (137–144) не менять. 3) `.has-sel.enter` (146–152) и `@media (prefers-reduced-motion: reduce)` (154–178) не менять; убедиться чтением, что `opacity` там нет.
verify: `npm run build` → exit 0; в `npm run tauri dev`: первое наведение после открытия — кольцо пульсирует (0.86 → 1) и не пропадает; повторное наведение на другой ярлык — `.enter` не переигрывается, мигания нет; DevTools → Rendering → emulate `prefers-reduced-motion: reduce` — кольцо и стрелка видны сразу, без pop; смена акцента при открытом меню — колесо пересобирается, серое видно, pop ожидаем.
result: из `@keyframes sel-ring-pop` (142-149) удалены `opacity: 0;` в `from` и `opacity: 1;` в `to`, остались `transform: scale(0.86)` / `scale(1)`; `@keyframes sel-pointer-pop` (151-158), `.has-sel.enter` (160-166) и `@media (prefers-reduced-motion: reduce)` (168-192) не тронуты, чтением подтверждено: `opacity` в них нет. build exit 0. Четыре наблюдения (первый hover / повторный hover / reduced-motion / config-changed) — ручные, не выполнялись.
## Инварианты (ломать нельзя)
- `setSelection()` в `src/overlay.ts` не меняется: семантика `active`/`has`, классы `on` и `enter`, `setSelection(-1, true)`.
- `#hub.show` и `has-sel` как раньше; в мёртвой зоне hub и `has-sel` скрыты. Геометрия (`geom.*`, радиус `R`), цвета ярлыков и подписи — вне правок.
- Не трогать `src-tauri/**`, `default_config.json`, `types.ts`, `package.json`, настройки UI, зависимости. Никаких коммитов, тегов, push; правки только в `src/overlay.css` (+ `overlay.ts:276` — единственный fallback из T3).
## Итоговая проверка
1. `cd F:\Python\tools\ai\opencode\slider ; npm run build ; $LASTEXITCODE` → `0` (только типы и синтаксис, визуал не проверяет).
2. `npm run tauri dev`, меню без наведения — круг и стрелка видны, серые, без ореола.
3. Навести на ярлык — цвет акцента, pop один раз. 4. Мёртвая зона — элементы видимы и снова серые, hub скрыт.
5. Повторное наведение — снова акцент, без перезапуска pop и без мигания в серый.
6. Смена акцента в настройках при открытом меню — колесо пересобирается, серое/акцент видно, pop ожидаем (не регрессия).
7. Догрузка иконки при открытом меню (слот с иконкой без кэша) — кольцо и стрелка посреди hover становятся видимыми серыми: известное ожидаемое поведение (`overlay.ts:164-167`), не чиним.
8. Закрыть по release/Escape — оверлей исчезает как раньше; переоткрыть — серый старт.
9. Открыть меню из трея → Preview (`tray.rs` → `crate::overlay::open(app, true)` → то же событие `menu`): серое кольцо и стрелка видны.
10. DevTools → emulate `prefers-reduced-motion: reduce` — элементы видны сразу, без анимации.
