# Tasks: явная стрелка (дуга + радиальный наконечник)

Основание: `spec.md`, `plan.md` §1-§7. Меняются только `src/overlay.ts` и `src/overlay.css`.
Визуальная приёмка (R1-R5, R7) — за пользователем, в задачах только статика.

## T1. Геометрия и два path в overlay.ts

- [x] T1. Геометрия и два path в overlay.ts
  result: геометрия sw/Ra/bx/by/Lh/tip и два path (`sel-arc`, `sel-tip`) в `src/overlay.ts:265-296`; `base` и старая `d` удалены. verify: pass

files:
- `src/overlay.ts`

steps:
1. В 259-273 убрать `base` и старую `d`; `tipMax` (259) и `R` (264) не менять. Ввести:
   `sw = min(6.5, max(3, 0.18*R))`, `Ra = max(8, R - sw/2 - 3)`, `bx = Ra*sin(15°)`,
   `by = -Ra*cos(15°)`, `Lh = max(7, 2*bx)`, `tip = min(gap, -by + Lh)`.
2. Path наконечника: `M 0 -tip L bx by L -bx by Z` (основание = хорда между концами дуги).
3. Path дуги: `M bx by A Ra Ra 0 1 1 -bx by` (330°, `large-arc=1`, `sweep=1`), linecap butt,
   `stroke-width = sw`; цвет не задавать — только CSS.
4. На месте 276 вставить `path.sel-arc` (fill none) и `path.sel-tip` (fill acc, stroke none),
   arc первым. `selPointer`/`selCircle`, append и порядок детей `wheel` (274-290) не менять.

done when: `base` отсутствует; в `g.sel-pointer-in` ровно два path (`sel-arc`, `sel-tip`);
`tip` не вычисляется через `tipMax`; при `R=32` значения `sw=5.76`, `Ra=26.12`, `tip≈38.8`
(plan §1) достижимы подстановкой.

verify: `npm run build`

## T2. CSS цветов и ось pop

- [x] T2. CSS цветов и ось pop
  result: `.sel-arc`/`.sel-tip` и `.on`-правила в `src/overlay.css:130-147`, `transform-box: view-box` в 116-121; модульные `originX/originY` и присвоение в `layout()` (588-589), transformOrigin через `querySelector<SVGGElement>(".sel-pointer-in")` в `renderWheel()` (340-341). verify: pass

files:
- `src/overlay.css`
- `src/overlay.ts`

steps:
1. Заменить 132-139 четырьмя правилами (plan §2): `.sel-pointer-in .sel-arc` (fill none, stroke
   `--sel-idle`), `.sel-tip` (fill `--sel-idle`, stroke none), `.on .sel-arc` (stroke `--accent`),
   `.on .sel-tip` (fill `--accent`), transitions на fill/stroke; подложек не добавлять.
2. В 116-121 `transform-box: fill-box; transform-origin: center` → `transform-box: view-box;`
   (scale `.7`/transition сохранить) — снимает смещение pop; 110-114, 123-130, 142-192 не трогать.
3. В `layout()` — модульные `originX = centerPhys.x*kx`, `originY = centerPhys.y*ky` (как в
   `translate` 565); в `layout()` origin не выставлять, только в `renderWheel()` — сразу после
   `pointerIn` (после 275): `const pi = selPointer.querySelector<SVGGElement>(".sel-pointer-in");
   if (pi) pi.style.transformOrigin = `${originX}px ${originY}px`;`. Generic обязателен:
   `firstElementChild` даёт `Element` без `.style` и валит strict `tsc`.

done when: нет `.sel-pointer-in path`; origin = 565 в px от центра wheel, выставлен при трёх вызовах
`renderWheel` (165/570/625); generic `querySelector<SVGGElement>`; нет `fill-box`; glow не на path.

verify: `npm run build`

## T3. Статическая самопроверка

- [x] T3. Статическая самопроверка
  result: сборка зелёная; изменены только `src/overlay.ts`, `src/overlay.css` (+ спека); дифф без `@keyframes`, без правок 142-192/421-449; 2 path, view-box, origin в `renderWheel` (167/597/652); ручные R1-R8 за пользователем. verify: pass

files:
- `src/overlay.ts`
- `src/overlay.css`

steps:
1. `npm run build` — зелёный; `git status --short` — изменены только два файла.
2. Объективные проверки диффа: ровно два `path` (arc, tip) внутри `sel-pointer-in`; нет новых
   `@keyframes`; нет правок в `overlay.css:142-192` и `overlay.ts:421-449`; `rotate(... pointerAngle)`
   только на `g.sel-pointer` (446); порядок детей `wheel`, `#hub`/`#wheel`/`sel-circle` не тронуты.
3. Сверить формулы с plan §1 и выписать в отчёт `sw/Ra/Lh/tip` для `R=18/32`.
4. В отчёт: что проверять пользователю — pop без «уезда» (R7), дуга+головка при `R=18` и `R=32`
   (R1-R3), наведение (R5), курсор по кругу (R6), клик (R8); контраст (R4) — на усмотрение
   пользователя, авто-проверки нет.

done when: сборка зелёная, дифф содержит только `src/overlay.ts` и `src/overlay.css`,
пункты 2-3 подтверждены в ответе.

verify: `npm run build`

Из `package.json`: `npm run build` (`tsc --noEmit && vite build`) — verify T1-T3; `npm run dev` —
ручной прогон пользователя; `git status --short` — состав правок в T3.
