# Tasks: масштаб только наведённой иконки

Спека: `spec.md`, план: `plan.md`. Единственный файл правок — `src/overlay.ts`, функция `updateScales()`
(номера строк ниже — ориентировочные, до правки: 400–435).
Только `i === active` даёт 1.10; все остальные — ровно 0.95, каждому слоту на каждом кадре.
Файл вне задачи: `src/overlay.css` уже имеет незакоммиченную правку (`M`) от предыдущей фичи — **не откатывать, не форматировать, не трогать**.
Все verify — PowerShell 5.1 из `F:\Python\tools\ai\opencode\slider`: только `Get-Content`/`Select-String`, без GUI.

## T1 — target по индексу вместо углового окна (код) ✅
result: в `updateScales()` target = `i === active ? 1.10 : 0.95`, угловая арифметика удалена (18 строк: +1/-17). verify: build exit 0, dead-count 0, 2 хунка в 404–422, один файл, status = ожидаемый набор + предсуществующий `?? .opencode/specs/overlay-ring-arrow-persist/`.
Файлы: только `src/overlay.ts` (`updateScales()`).
Шаги:
1. Снять baseline: `git status --porcelain` (ожидается `M src/overlay.css` и `?? .opencode/specs/...`).
2. Удалить в `updateScales()`: `const c = toCss()`, `dx`, `dy`, `norm`, `cangle`, `astep`, `mmul` и весь блок `if (active >= 0) { ... }` с `centerA`/`adiff`/`t`.
3. В цикле оставить `let target = 0.95; if (active >= 0 && i === active) target = 1.10;`.
4. Сохранить: `count`-guard, пересоздание `curScale`, `SCALE_STEP_CAP = 1/60` и формулу шага, `toFixed(3)` и запись в `.node > .node`, ровно один `curScale[i] = s` на итерацию.
5. Ничего не менять в `pointerLoop`, `animLoop`, `renderWheel`, `toCss()`, CSS и Rust.

verify (без GUI):
- `cd F:\Python\tools\ai\opencode\slider; npm run build; $LASTEXITCODE` → 0, без `noUnusedLocals`/`noUnusedParameters`.
- Мёртвая арифметика только в теле функции (окно до закрывающей скобки на колонке 0, номера строк не используются):
  `$src = Get-Content src\overlay.ts; $i = (Select-String -Path src\overlay.ts -Pattern 'function updateScales').LineNumber; $end = $i; while ($end -lt $src.Count -and $src[$end] -ne '}') { $end++ }; ($src[($i-1)..$end] | Select-String -Pattern 'mmul|cangle|centerA|astep|adiff|dx|dy|norm').Count` → 0.
- Локализация правки: `git diff -U0 -- src/overlay.ts | Select-String '^@@'` → каждый хунк внутри `updateScales()` (старые номера — в диапазоне функции до правки, новые — после; границы брать из файла: `Select-String -Path src\overlay.ts -Pattern '^function '`).
- `git diff --stat -- src/overlay.ts` → только счётчик: один файл, удалено больше, чем добавлено.
- `git status --porcelain` → ровно `M src/overlay.css`, `M src/overlay.ts`, `?? .opencode/specs/`.

result: diff-фрагмент `updateScales` после правки, вывод build, вывод остальных команд, `git status --porcelain` до/после.

## T2 — статическая проверка кода (правок нет, только чтение)
Файлы: `src/overlay.ts` — только чтение.
Шаги:
1. Угловой арифметики нет нигде в файле: `mmul`, `cangle`, `centerA` удалены полностью.
2. Внутри тела `updateScales()` нет `astep`/`adiff`/`dx`/`dy`/`norm`; в `pointerLoop` и `hoverIndex` они остаются — другой скоуп.
3. `toCss()` остаётся; `updateScales();` вызывается ровно дважды (`animLoop`, `pointerLoop`); target выставляется каждому `i`, застревания `curScale` нет.
4. Краевые случаи по коду: `count = 0` → ранний return; `count = 1` → наведённый 1.10, иначе 0.95; `count = 2` → сосед строго 0.95.
5. `renderWheel` по-прежнему делает `curScale = new Array(n).fill(1)`: после догрузки иконки первый кадр сводит 1.0 → 0.95/1.10, правок не требует.

verify (без GUI):
- `(Select-String -Path src\overlay.ts -Pattern 'mmul|cangle|centerA').Count` → 0.
- `$src = Get-Content src\overlay.ts; $i = (Select-String -Path src\overlay.ts -Pattern 'function updateScales').LineNumber; $end = $i; while ($end -lt $src.Count -and $src[$end] -ne '}') { $end++ }; ($src[($i-1)..$end] | Select-String -Pattern 'mmul|cangle|centerA|astep|adiff|dx|dy|norm').Count` → 0.
- `(Select-String -Path src\overlay.ts -Pattern 'function updateScales').Count` → 1 и `(Select-String -Path src\overlay.ts -Pattern 'updateScales\(\);').Count` → 2.
- `(Select-String -Path src\overlay.ts -Pattern 'toCss\(').Count` → ≥ 3 (определение + `hoverIndex` + `pointerLoop`; вызов внутри `updateScales` удалён).
- `(Select-String -Path src\overlay.ts -Pattern 'let target = 0\.95').Count` → 1, `(Select-String -Path src\overlay.ts -Pattern 'i === active').Count` → 1.

result: вывод всех пяти команд, по одному предложению на каждый краевой случай, вывод «правок вне T1 не было».

## Инварианты
- `SCALE_STEP_CAP = 1/60`, линейный шаг `cur + sign(delta) * CAP` и частота вызовов — без изменений (CSS `transition` на `transform` у `.node` нет, `overlay.css:72–75`; плавность только от JS).
- `toFixed(3)` и запись в `.node > .node` (не во внешний `g.node`) — обязательны.
- `.slot.on .tile`, `.ico`, `iconSize`, геометрия колеса, `#hub`/`has-sel`, CSS и Rust — не трогать.
- Правки предыдущей фичи (`--sel-idle`, `.sel-circle`, `.sel-pointer` в `src/overlay.css`) — не трогать, не откатывать.
- Никаких коммитов, тегов, пушей и релизов от builder.

## Итоговая проверка
1. `npm run build` → код 0.
2. `git diff -U0 -- src/overlay.ts` — все хунки внутри `updateScales()`; `git diff --stat` — только счётчик.
3. `git status --porcelain` → ровно `M src/overlay.css`, `M src/overlay.ts`, `?? .opencode/specs/`; других изменённых файлов нет.
4. Визуальные сценарии (ручной прогон через `npm run tauri dev`, для builder не блокирующие): 1) наведение — растёт только он, сосед 0.95; 2) переход ярлык → ярлык — оба едут одновременно, без «горба» через 1.0; 3) мёртвая зона/центр — плавно к 0.95 без щелчка; 4) открытие колеса — старт с 1.0, наведённый к 1.10; 5) смена темы/акцента — то же поведение; 6) 6+ ярлыков — эффект точечный, соседи неподвижны.
5. Пересборку релиза выполняет оркестратор отдельным шагом; builder этого не делает.
