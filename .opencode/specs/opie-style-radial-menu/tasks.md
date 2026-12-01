# Tasks — анимация радиального меню как в OPie

Порядок: T1 → T2 → T3 → T4 → T5 → T6 → T7 → T8 (T2…T7 зависят от движка T1-T3). Правило: одна задача — один verify, одной командой PowerShell (без `&&`), с `if ($LASTEXITCODE -ne 0) { throw '...' }` после `npm`/`npx`. Все счётные проверки идут через `[regex]::Matches((Get-Content <path> -Raw), ...)`, чтобы не зависеть ни от номеров строк, ни от пробелов, ни от того, в какой строке лежит конструкция. Проверяем только то, что делает сама задача; если verify упал — правится только эта задача. Правок OPie, `.rs`, git-команд — нет.

## T1: Константы-маппинги времени и шагов
- files: src/overlay.ts
- depends: none
- do: 1) рядом с `TAU` добавить `function animDurMs()` = clamp(`cfg.appearance.zoomMs`, 100…600) и `function pointerMul()` = clamp(`appearance.pointerSpeed`, 0.4…3) — прямой множитель, не `2^k`; 2) добавить `const SCALE_STEP_CAP = 1 / 60` (аналог `XTScaleSpeed=0`, OneRingIndication.lua:89-92); больше ничего в файле не менять.
- verify: `$t = Get-Content src\overlay.ts -Raw; if (([regex]::Matches($t,'function animDurMs')).Count -lt 1 -or ([regex]::Matches($t,'function pointerMul')).Count -lt 1 -or ([regex]::Matches($t,'SCALE_STEP_CAP')).Count -lt 1) { throw 'missing constants' }; 'OK'`
- done: вывод `OK`; существующие clamp в `applyAppearance` не тронуты.
- result: добавлены animDurMs() (clamp 100…600), pointerMul() (clamp 0.4…3) и SCALE_STEP_CAP = 1/60; applyAppearance не тронут. verify: OK

## T2: Движок зум-ина + видимость и старт указателя (характеристика 1)
- files: src/overlay.ts, src/overlay.css
- depends: T1
- do: 1) `anim = { phase, eleft, dur }`, `animLoop(ts)` (`dt ≤ 50 мс`, `d = max(0, eleft/dur)`), `applyRingFrame(d)` с `scale = 1/Math.max(0.2, Math.cos(65*(Math.PI/180)*d))`, `opacity = 1-d`; при `d === 0` → `phase="idle"`; 2) в `openMenu` вместо `stage.classList.add("open")` — `dur = animDurMs()`, `phase="open"`, кадр `d=1`, запуск `animLoop`; `pointerLoop` стартует из `animLoop` на первом кадре `idle`; 3) в `overlay.css` убрать только то, что прячет иконки: блок `.node > .node { opacity: 0; scale: .55 }` (89-98), `#stage.open .node > .node` (100-104), `#stage.open .ico` (79-82) и `transition: opacity 0.2s` внутри `#stage` (29-31); в блоке `#stage` поставить `opacity: 1`, у `.ico` — `opacity: 1; transform: none` без transition; правила `.slot.on .node > .node` и `#stage.closing` не трогать (это T4); 4) убрать запись `--delay/--dur/--tx/--ty` и `transitionDelay/transitionDuration` (155-159, 179-180).
- verify: `$t = Get-Content src\overlay.ts -Raw; $c = Get-Content src\overlay.css -Raw; if (([regex]::Matches($t,'function animLoop')).Count -lt 1) { throw 'no animLoop' }; if (([regex]::Matches($t,'1 ?/ ?Math\.max\(0\.2')).Count -lt 1) { throw 'no zoom formula' }; if (([regex]::Matches($t,'pointerLoop')).Count -lt 2) { throw 'pointer loop not wired' }; if (([regex]::Matches($c,'#stage\.open \.node > \.node')).Count -ne 0) { throw 'old reveal rule' }; if (([regex]::Matches($c,'transition:\s*opacity\s+0\.2s')).Count -ne 0) { throw 'stage opacity transition' }; npx tsc --noEmit; if ($LASTEXITCODE -ne 0) { throw 'tsc' }; 'OK'`
- done: `OK`; после T2 оверлей открывается зумом, иконки видны, указатель вращается.

## T3: Зум-аут с разлётом для run и dismiss (характеристики 2, 6, 7)
- files: src/overlay.ts
- depends: T2
- do: 1) в `applyRingFrame` фаза close: `scale = 1.75 - 0.75*d`, `opacity = d`, `baseAngle = 45 - offset + 45*d` (delta = `eleft/zoomMs`), каждому сектору `translate` на `(1-d)*150px` вдоль нормали `baseAngle-90°` — target только внутренний узел `.node > .node`; 2) `closeMenu`: обе ветки (`run` и `dismiss`) → `phase="close"`, `eleft = animDurMs()`, `finish()` вызывается из `animLoop`; удалить обратный каскад `--delay/--dur` (394-406) и `stage.style.transition = "none"` (388-390); 3) `invoke("execute_action")` оставить первым в ветке `run` (350-353).
- verify: `$t = Get-Content src\overlay.ts -Raw; if (([regex]::Matches($t,'--delay|--dur')).Count -ne 0) { throw 'cascade left' }; if (([regex]::Matches($t,'1\.75\s*-\s*0\.75')).Count -lt 1) { throw 'no zoom-out' }; if (([regex]::Matches($t,'\(1\s*-\s*d\)\s*\*\s*150')).Count -lt 1) { throw 'no spread' }; if (([regex]::Matches($t,'execute_action')).Count -lt 1) { throw 'action call lost' }; 'OK'`
- done: `OK`; закрытие обоих видов ~300 мс, действие запускается немедленно.

## T4: CSS — снять каскад/transition `.node`, тайминг центра (характеристики 1, 2, 5)
- files: src/overlay.css
- depends: T2
- do: 1) удалить `#stage.closing { ... }` (37-40), `#stage.closing .node > .node { ... }` (122-129) и `.slot.on .node > .node { scale(1.05) }` (114-116); 2) снять `transition: transform ...` с `.node` (107-112) — transition остаётся только на `.tile`; 3) в существующий блок `#stage` (после T2 в нём уже `opacity: 1`) **точечно** дописать `transition: none; will-change: transform, opacity`, не переписывая блок; добавить `--glow: 300ms` и перевести `.sel-circle`/`.sel-glow`/`.sel-pointer` (144-167) с `--hover` на `--glow`; `.sel-glow.on { opacity: 1 }` не менять.
- verify: `$c = Get-Content src\overlay.css -Raw; if (([regex]::Matches($c,'#stage\.closing')).Count -ne 0) { throw 'closing rules left' }; if (([regex]::Matches($c,'scale\(1\.05\)')).Count -ne 0) { throw 'hover scale left' }; if (([regex]::Matches($c,'transition:\s*transform\s+var')).Count -ne 0) { throw 'node transition left' }; if (([regex]::Matches($c,'will-change:\s*transform')).Count -lt 1) { throw 'no will-change' }; if (([regex]::Matches($c,'--glow:\s*300ms')).Count -lt 1) { throw 'no glow timing' }; 'OK'`
- done: `OK`; каскада и transition на `.node` нет, свечение центра 300 мс.

## T5: Указатель с тремя ветками и градусным синусом (характеристика 3)
- files: src/overlay.ts
- depends: T1
- do: 1) в `pointerLoop` заменить одиночную `rate` на ветки OPie: `adiff>60 → 420+120*Math.sin(Math.min(90,adiff-60)*Math.PI/180)`, `15<adiff≤60 → 180+240*Math.sin(Math.min(90,(adiff-15)*2)*Math.PI/180)`, иначе `20+160*Math.sin(Math.min(90,adiff*6)*Math.PI/180)`; 2) шаг `= rate*dt*pointerMul()`; 3) снап при `adiff ≤ step` сохранить (340-341).
- verify: `$t = Get-Content src\overlay.ts -Raw; if (([regex]::Matches($t,'Math\.PI ?/ ?180')).Count -lt 3) { throw 'degrees' }; if (([regex]::Matches($t,'420\s*\+\s*120')).Count -lt 1) { throw 'fast branch' }; if (([regex]::Matches($t,'20\s*\+\s*160')).Count -lt 1) { throw 'fine branch' }; if (([regex]::Matches($t,'pointerMul\(\)')).Count -lt 1) { throw 'no speed factor' }; 'OK'`
- done: `OK`; на малых углах указатель ползёт плавно, на больших — рывком.

## T6: Подсветка сектора во внутренний узел (характеристика 4)
- files: src/overlay.ts
- depends: T2
- do: 1) `curScale: number[]` в `buildWheel`, начальное значение 1; 2) цель в `animLoop`/`updateHover`: `astep = 360/count`, `mmul = count > 5 ? count/6 : 1.25`, отклонение `adiff = min((astep*(i-1)-cangle) % 360, (cangle-astep*(i-1)) % 360)`; `adiff ≤ astep/2` → `1.10`, `adiff ≤ astep*mmul` → линейно гаснет к `1.0`, иначе `0.95`; при `active === -1` все `0.95`; 3) шаг к цели не более `SCALE_STEP_CAP` за кадр; 4) писать `transform: scale()` только в **внутренний** узел `meta[i].el.querySelector(".node > .node")` — внешний `g.node` держит SVG `transform="translate(...)"` (151-154); `setSelection` (251-261) не включает CSS-масштаб.
- verify: `$t = Get-Content src\overlay.ts -Raw; if (([regex]::Matches($t,'\.node > \.node')).Count -lt 1) { throw 'inner node target' }; if (([regex]::Matches($t,'SCALE_STEP_CAP')).Count -lt 2) { throw 'cap not used' }; if (([regex]::Matches($t,'0\.95')).Count -lt 1) { throw 'no far scale' }; if (([regex]::Matches($t,'1\.10|1\.1\b')).Count -lt 1) { throw 'no hover scale' }; if (([regex]::Matches((Get-Content src\overlay.css -Raw),'scale\(1\.05\)')).Count -ne 0) { throw 'css scale left' }; npx tsc --noEmit; if ($LASTEXITCODE -ne 0) { throw 'tsc' }; 'OK'`
- done: `OK`; иконки остаются на местах, наведённый сектор ≈1.10× плавно.

## T7: Уборка мёртвого кода и сборка фронтенда
- files: src/overlay.ts, src/overlay.css
- depends: T3, T4, T5, T6
- do: 1) удалить неиспользуемые `zoomStep`, `--zoom` у `#stage`, мёртвые ветки `isClosing`/`closeTimer` и лишние таймеры; 2) удалить ставшие мёртвыми правила `#stage.open { ... }` и `#stage.open .ico` в `overlay.css` — видимостью управляет только JS-кадр; 3) убедиться, что нет `opacity: 0` у `#stage`, нет `classList.add("open")`, `finish` в `closeMenu` вызывается только из `animLoop`.
- verify: `npm run build; if ($LASTEXITCODE -ne 0) { throw 'build' }; $t = Get-Content src\overlay.ts -Raw; $c = Get-Content src\overlay.css -Raw; if (([regex]::Matches($t,'classList\.add\("open"\)')).Count -ne 0) { throw 'old open path' }; if (([regex]::Matches($c,'#stage\.open')).Count -ne 0) { throw 'dead open rule' }; if (([regex]::Matches($t,'--zoom')).Count -ne 0) { throw 'dead zoom var' }; 'OK'`
- done: `OK`; `dist` обновлён, старых путей раскрытия нет.

## T8: Пересборка exe и приёмка (характеристики 1-7)
- files: src-tauri/target/release/slider.exe, release/Slider.exe
- depends: T7
- do: 1) `npm run build; npx tauri build --no-bundle` с проверкой кодов возврата; 2) `Copy-Item src-tauri\target\release\slider.exe release\Slider.exe -Force`; 3) сверить даты артефакта и прогнать демо.
- verify: `npm run build; if ($LASTEXITCODE -ne 0) { throw 'build' }; npx tauri build --no-bundle; if ($LASTEXITCODE -ne 0) { throw 'tauri' }; Copy-Item src-tauri\target\release\slider.exe release\Slider.exe -Force -ErrorAction Stop; if (-not (Test-Path release\Slider.exe)) { throw 'no artifact' }; if ((Get-Item release\Slider.exe).LastWriteTime -lt (Get-Item src-tauri\target\release\slider.exe).LastWriteTime) { throw 'stale exe' }; (Get-Item release\Slider.exe).LastWriteTime`
- done: вывод — дата, не старше исходного бинарника; запуск `release\Slider.exe --demo` даёт: раскрытие ≈2.37×→1× за 300 мс без «лесенки», закрытие до 1.75× с разлётом, указатель догоняет с замедлением, сектор ≈1.10×, свечение центра ~300 мс, отмена в мёртвой зоне без запуска, выбор запускает приложение сразу и гасит кольцо плавно.
