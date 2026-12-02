# Plan: масштаб только наведённой иконки

Спека: `spec.md`. Единственная точка правки — `updateScales()` в `src/overlay.ts`.
Номера строк в тексте ниже — **ориентировочные, до правки** (после удаления ~16 строк всё сдвинется).

## Решение по логике
Заменить выбор target на сравнение индекса, без угловой арифметики:

```ts
let target = 0.95;
if (active >= 0 && i === active) target = 1.10;
```

- `active` — уже вычисленный индекс под курсором (`updateHover`/`setSelection`), отдельная проверка угла не нужна (допущение спеки).
- `active = -1` → все слоты идут к 0.95 (FR2, FR6).
- Переход ярлык → ярлык: в одном кадре старый слот получает 0.95, новый 1.10, оба едут через `SCALE_STEP_CAP` (FR4).

## Решение по мёртвому коду
Удалить целиком объявления, используемые только внутри `updateScales()`: локальный `c` (`toCss()`), `dx`, `dy`, `norm`, `cangle`, `astep`, `mmul`, `centerA`, `adiff`, `t` — вместе с блоком `if (active >= 0) { ... }`.

Обоснование: `mmul`, `cangle`, `centerA` встречаются только в `updateScales()` — проверяемо по всему файлу: `(Select-String -Path src\overlay.ts -Pattern 'mmul|cangle|centerA').Count` → 0 после правки.
**Исключения:** `adiff`/`norm` есть и в `pointerLoop` (угловая скорость указателя), `dx`/`dy` — в `hoverIndex` (радиус и угол под курсором). Поэтому скоуп проверяется по телу функции, а не по файлу.
`toCss()` нужен вне `updateScales` (`hoverIndex`, `pointerLoop`), удаляется только локальный `c`.

## Уточнения по фактам (после ревью)
- Интерполяция в `updateScales` **линейная с абсолютным шагом**: `SCALE_STEP_CAP = 1/60`, `s = cur + sign(delta) * CAP`, пока `|delta| > CAP`. Это не множитель `k`; прежняя формулировка researcher'а неверна. Шаг не трогать.
- `.node` в `overlay.css:72–75` задаёт только `transform-box`/`transform-origin`, CSS `transition` на `transform` **нет**. Плавность даёт только JS-цикл (`updateScales` из `animLoop` и `pointerLoop`, ровно 2 вызова: `(Select-String -Path src\overlay.ts -Pattern 'updateScales\(\);').Count` → 2), поэтому нельзя менять ни шаг, ни частоту вызовов, ни `toFixed(3)`.

Сохранить без изменений: `count`-guard, пересоздание `curScale` при смене длины, `SCALE_STEP_CAP = 1/60`, формулу шага, `toFixed(3)` и запись в `.node > .node` (иначе тайл прыгнет в центр кольца).

## Шаги
1. Подтвердить по файлу, что `mmul`/`cangle`/`centerA` не выходят за `updateScales()`. Для `astep`/`adiff`/`dx`/`dy`/`norm` — проверять только тело функции (они есть в `pointerLoop` и `hoverIndex`).
2. В `updateScales()` удалить блок углов (объявления `c`…`mmul`) и ветку `if (active >= 0) { ... }`, оставив компактный выбор target по `i === active`.
3. Проверить, что цикл по-прежнему выставляет target для **каждого** `i` на каждом кадре (нет «застревания» `curScale`): ровно один `curScale[i] = s` на итерацию.
4. Убедиться, что вызовы не менялись: `animLoop` и `pointerLoop`, по одному на кадр (`updateScales();` → 2 совпадения, `function updateScales` → 1).
5. Проверить краевые случаи: `count = 1` (active 0 → 1.10, иначе 0.95), `count = 2` (сосед строго 0.95), `count = 0` (ранний return). Деления на ноль больше нет: `astep`/`mmul` удалены.
6. Проверить `renderWheel` (`curScale = ...fill(1)`): после догрузки иконки первый кадр плавно сводит 1.0 → 0.95/1.10, как сейчас; ничего не менять.
7. `npm run build` — единственная автоматическая проверка.

## Verify
- `npm run build` — успешная сборка (TypeScript + Vite), без `noUnusedLocals`/`noUnusedParameters` от удалённого кода.
- Тело `updateScales()` чистое: `mmul|cangle|centerA|astep|adiff|dx|dy|norm` → 0 совпадений внутри функции (команда — в `tasks.md`, T1/T2).
- `toCss(` → ≥ 3 (определение + `hoverIndex` + `pointerLoop`; вызов внутри `updateScales` удалён).
- `git diff -U0 -- src/overlay.ts | Select-String '^@@'` — все хунки внутри `updateScales()`: номера каждого `@@` лежат между строкой `function updateScales` и следующим `function` (границы брать из файла на момент проверки, не из этого плана). `git diff --stat -- src/overlay.ts` — только счётчик: один файл, удалено больше, чем добавлено.
- `git status --porcelain` после правки: `M src/overlay.css`, `M src/overlay.ts`, `?? .opencode/specs/` — ровно этот набор, других изменённых файлов нет.
- Визуальные сценарии (наведение / переход / мёртвая зона / открытие колеса / смена темы / 6+ ярлыков) — ручной прогон через `npm run tauri dev`; для builder не блокирующие.

## Вне скоупа
- CSS, keyframes, `prefers-reduced-motion`, `.tile`/`.ico`/`.slot.on`, `iconSize`, геометрия колеса.
- Правки предыдущей фичи (`--sel-idle`, `.sel-circle`, `.sel-pointer` в `src/overlay.css`), Rust, конфиг, коммиты/релизы, добавление тестов.

## Риски и откат
- **Цель, а не риск:** сосед больше не получает промежуточный масштаб (ранее ≈1.033 при 2 слотах). Визуально это и требуется.
- Застревание `curScale` невозможно, пока target считается для всех `i` в цикле; шаг 3 плана это фиксирует. На многих ярлыках (>6) соседние сектора раньше слегка подрастали — теперь нет, это ожидаемо по FR1.
- Откат: правка изолирована в одной функции — `git checkout -- src/overlay.ts`.
