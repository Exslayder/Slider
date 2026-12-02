# Plan: явная стрелка (дуга почти полного круга + радиальный наконечник)

Основание: `spec.md` (R1-R8, A1-A4). Дуга почти замыкается (разрыв 30° сверху), наконечник —
треугольник, чьё основание лежит на концах дуги (зазор 0), вершина на оси вращения («вверх»).
Галочка-штрих не делается (A1).

## 1. Геометрия (все размеры от `R`; `R` и `tipMax` не меняются)
```
sw  = min(6.5, max(3, 0.18*R))     // толщина дуги
Ra  = max(8, R - sw/2 - 3)         // радиус дуги: внутри кольца, зазор 3 px до stroke
half = 15°                          // половина разрыва у головки (всего 30°)
bx  = Ra*sin(half)                  // полуширина наконечника = полухорда
by  = -Ra*cos(half)                 // y основания (= концы дуги)
Lh  = max(7, 2*bx)                  // длина головки ≈ ширине (отношение ~1.0)
tip = min(gap, -by + Lh)            // вершина; страховка, см. ниже
```
Числа (дефолт `deadZone=52` → `R=32`; `R=18` — минимум; `R=40` недостижим, т.к. `R ≤ 33`):

| R  | sw   | Ra    | ширина 2·bx | Lh   | by      | tip   |
|----|------|-------|-------------|------|---------|-------|
| 18 | 3.24 | 13.38 | 6.93        | 7.0  | -12.92  | 19.92 |
| 32 | 5.76 | 26.12 | 13.52       | 13.5 | -25.24  | 38.76 |
| 40 | 6.50 | 33.75 | 17.47       | 17.5 | -32.60  | 50.07 |

Проверка клиренса: `gap ≥ R+9` (из формулы `R`), а нужно `tip ≈ 1.48·Ra`.
`R=18` → 19.9 < 27; `R=32` → 38.8 < 41; `R=33` → 40.1 < 42, т.е. в дефолтных и типовых
конфигах головка не обрезается, `tipMax=40` в длину не вмешивается (он остаётся только
внутри формулы `R`). Страховочный `min(gap, …)` срабатывает только в крайних конфигах
(малый `gap` при большом кольце) и безопасен: основание остаётся на хорде, фигура не рвётся,
уменьшается лишь вылет вершины.

Наконечник: `M 0 -tip L bx by L -bx by Z` (плоское основание = хорда между концами дуги).
Дуга: от `(bx, by)` по часовой до `(-bx, by)`, 330° → `M bx by A Ra Ra 0 1 1 -bx by`
(`large-arc=1`, `sweep=1`), `stroke-linecap: butt`, `stroke-width = sw` из TS.
Стык: концы дуги и основание головки — одни и те же точки `(±bx, by)`, зазор 0.

## 2. Точки изменения
`src/overlay.ts`:
- `259-273`: убрать `base` и старую `d`; ввести `sw`, `Ra`, `bx`, `by`, `Lh`, `tip` по §1.
- `276`: вместо одного `path` — два: `path.sel-arc` (fill none, `stroke-width=sw`, цвет не
  задавать) и `path.sel-tip` (`fill: acc`, stroke none); arc вставляется раньше tip.
- `274-275` (`pointer`, `pointerIn`) и `277-290` (`append`, `selPointer`/`selCircle`, порядок
  в `wheel`): без правок, кроме строки origin сразу после `275` (см. §4). Вызовы `165`, `570`,
  `625` не меняются — origin выставляется внутри `renderWheel()`.

`src/overlay.css`:
```css
.sel-pointer-in .sel-arc { fill: none; stroke: var(--sel-idle); transition: stroke var(--hover,90ms) ease; }
.sel-pointer-in .sel-tip { fill: var(--sel-idle); stroke: none; transition: fill var(--hover,90ms) ease; }
.sel-pointer.on .sel-arc { stroke: var(--accent); }
.sel-pointer.on .sel-tip { fill: var(--accent); }
```
- `132-139`: заменить **только** эти строки (общий `.sel-pointer-in path` и `.on ... path`).
- `116-121`: `transform-box: fill-box; transform-origin: center` → `transform-box: view-box;`
  (`scale(.7)` и `transition` оставить). Запрет с 116-121 снимается осознанно (п. 4).
- `110-114` (`.sel-pointer`), `123-130` (glow `.on`), `142-192` — не трогать.

## 3. Вращение
`rotate(pointerAngle)` ставится на `g.sel-pointer` (`446`); дуга и головка внутри
`pointerIn` → вращаются вместе. Нельзя: править `pointerLoop`/`pointerAngle`/`pointerMul`,
добавлять transform на `pointerIn` кроме scale, переносить `setAttribute("transform")` на детей.

## 4. Pop, состояния, reduced-motion
- Ось: bbox `pointerIn` несимметричен (дуга почти круг, головка сверху) → `fill-box/center`
  даёт смещённую ось. Решение: `transform-box: view-box` (§2) + origin в px от центра `wheel`,
  т.е. ровно те же значения, что в `translate(...)` строки 565.
- Ставить origin **внутри `renderWheel()`, сразу после создания `pointerIn` (`275`)**:
  `const pi = selPointer.querySelector<SVGGElement>(".sel-pointer-in");`
  `if (pi) pi.style.transformOrigin = `${originX}px ${originY}px``.
  Generic `querySelector<SVGGElement>` обязателен — `firstElementChild` даёт `Element` без
  `.style` и валит `tsc --noEmit`.
- `renderWheel()` вызывается трижды — `165` (preloadIcons), `570` (layout), `625`
  (config-changed) — и каждый раз чистит `wheel.innerHTML` и пересоздаёт `pointerIn`;
  origin только внутри функции, иначе теряется и `view-box` берёт дефолт `50% 50%`
  (центр viewBox) → «уезд» при `scale(.7)`/pop.
- `originX/originY` считать в `layout()` (`centerPhys.x*kx`, `centerPhys.y*ky`) и хранить
  в модульных переменных; `renderWheel()` их подставляет (альтернатива — `svg.viewBox.baseVal`).
  Точка инвариантна к `rotate` на родителе (`446`).
- idle: `--sel-idle` на обоих; on: `--accent` (класс ставит `setSelection`, `319-329`, не
  трогать) + glow только на `.sel-pointer.on`.
- Вход: `sel-pointer-pop` (scale .7→1) на `pointerIn`, новых keyframes нет; reduced-motion
  (`168-192`) уже обнуляет transform/animation — новых правил не нужно.

## 5. Порядок работ и проверка
1. `overlay.ts:259-273` (геометрия) и строка `276` (два path); `274-275`, `277-290` не трогать.
2. `overlay.ts` — модульные `originX/originY` в `layout()` + строка origin после `275`
   внутри `renderWheel()`.
3. `overlay.css:132-139` — цвета; `overlay.css:116-121` — `transform-box: view-box`.
4. `npm run build` → без ошибок типов; затем `npm run dev`: вызов меню (pop не «уезжает»),
   наведение (цвет+glow), курсор по кругу, клик, `R≈18` и `R=32` (уменьшить `deadZone`/`radius`
   в настройках), тёмный и светлый фон, reduced-motion, смена конфига при открытом меню
   (третий вызов `renderWheel`).

## 6. Риски и откат
- Кольцо `r=R` проходит по головке (основание внутри, вершина на ~6.8 px снаружи при `R=32`).
  Принято (R1): в `.on` цвет один — шва нет; в idle линия кольца на 2.5 px плотнее.
  Подрезать `tip` под `R` **нельзя** (делает головку короткой и ломает стык с дугой).
- Ошибка в origin → при входе стрелка «уезжает» от кольца: сверить с translate (565).
- `drop-shadow` на крупной заливке: следить, что край головки не размывается.
- rAF: два path в вращаемой группе, фильтр только на `.on` — профиль не хуже текущего.
- Откат: вернуть `overlay.ts:259-276` (старые `tip`/`base`/`d` и один path), снять строку
  origin, вернуть `overlay.css:116-121` и `overlay.css:132-139`.

## 7. Не трогать
`pointerLoop`/`pointerMul`/`pointerAngle` и сглаживание (`16-19`, `421-449`), `pointerSpeed`,
`settings.ts`/`settings.css`/`types.ts`, `src-tauri/*`, `overlay.html`, `dist/`.
