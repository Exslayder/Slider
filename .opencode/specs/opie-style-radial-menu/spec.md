# Spec — анимация радиального меню как в OPie

## Проблема / цель
Сейчас (`src/overlay.ts:137-159`, `overlay.css:84-129`) кольцо раскрывается «каскадом из центра»: каждый узел летит от центра (`translate: -1.6×--tx`, `scale .55`) с `cubic-bezier(.16,1,.3,1)` и задержкой `i*zoomStep`, закрытие — обратный каскад ≤180 мс (`overlay.ts:394-406`), выбор действия — мгновенное исчезновение (`overlay.ts:385-391`).
В OPie такого нет: кольцо целиком приходит **зумом** (масштаб + альфа, линейно по времени, без per-icon задержек), наведение даёт плавное масштабирование сектора и «догоняющий» вращающийся указатель, закрытие — симметричный зум-аут с разлётом иконок по касательной.
Цель: привести анимацию оверлея slider к наблюдаемому поведению OPie. Воспроизводим **7** характеристик (п.1-7); `fastOpen` вынесен в «Вне области».

## Источники поведения (read-only)
`D:\Games\Wow\CVPatch\Interface\AddOns\OPie\OneRingIndication.lua`
- `ORI_Show` (461) — старт, `frame.eleft = config.XTZoomTime * (fastOpen and 0.5 or 1)` (471); `ORI_Hide` (505).
- `ORI_ZoomIn` (435-441): `delta = max(0, eleft/XTZoomTime)`, `scale = RingScale/max(0.2, cos(65*delta))`, `alpha = 1-delta`.
- `ORI_ZoomOut` (442-458): `scale = RingScale*(1.75-0.75*delta)` при `MISpinOnHide`, иначе `RingScale*delta`; `alpha = delta`; разлёт иконок `prog = (1-delta)*150*clamp(fps/60,0.5,1)`, `baseAngle = 45-offset+45*delta`.
- `ORI_Update` (358-434): `arate` (374-381), `abound = arate/GetFramerate()*2^XTPointerSpeed` (382-384), снап при `adiff < abound`; `GetSelectedSlice` (236-239, `radius < 40` → 0); `LockHighlight/UnlockHighlight` (430-432).
- `ORMI_SetScaleSmoothly` (89-92): шаг за кадр ограничен `2^XTScaleSpeed/GetFramerate()`; `MIScale` (409-424): максимум `1.07+0.03*cos(...)`, соседи до 1.0 в зоне `mmul = count>5 and count/6 or 1.25` сектора, без выбора все `0.95`.
- `ORI_UpdateCenterIndication` (257-321): цвет центра/указателя/свечения = доминирующий цвет сектора; свечение `alpha 0 → 0.5` за 300 мс и `0.5 → 0` за 300 мс (304-318) — амплитуду берём 1.0, см. п.5.
- `GhostIndication:AnimateShow/AnimateHide` (184-192): превью подкольца `0→1` за `XTZoomTime/2`, `1→0` за `XTZoomTime`; `scale 0.80` (171).
- Дефолты (3-5): `XTZoomTime=0.3`, `XTScaleSpeed=0`, `XTPointerSpeed=0`. Слайдеры — `OPieConfig.lua:142-144`.

## Воспроизводимые характеристики (7)
1. **Раскрытие (зум-ин)**: `d = eleft/zoomMs` (1→0), `scale = 1/max(0.2, cos(65°·d))`, `alpha = 1-d`. d-шкала: `d=1 → 2.37×/alpha 0`; `d=0.75 → 1.52×/0.25`; `d=0.5 → 1.19×/0.50`; `d=0.25 → 1.04×/0.75`; `d=0 → 1.00×/1.00`. Для `zoomMs=300`: t=0 → d=1 (2.37×), t=150 мс → d=0.5 (1.19×), t=300 мс → d=0 (1.00×). Никаких per-icon задержек и полёта от центра.
2. **Закрытие (зум-аут)**: те же 300 мс, `d = eleft/zoomMs` (300 мс — дефолт при `zoomMs=300`); `scale = 1.75 - 0.75·d`, `alpha = d`; плюс разлёт секторов по касательной: `baseAngle = 45 - offset + 45·d`, смещение `(1-d)*150 px` вдоль нормали `baseAngle-90°`, применяется только к внутреннему узлу `.node > .node` (внешний `g.node` держит SVG `translate(...)`).
3. **Указатель-«догоняющий»**: каждый кадр по скачку угла `adiff`: `>60°` → `420+120·sin(min(90,adiff-60))`; `15…60°` → `180+240·sin(min(90,(adiff-15)·2))`; `≤15°` → `20+160·sin(min(90,adiff·6))` (град/с). Аргумент синуса в градусах — `Math.sin(x*Math.PI/180)`. Шаг `= arate·dt·clamp(pointerSpeed, 0.4, 3)` (прямой множитель, как текущий код `overlay.ts:335`; шкала OPie `2^k` не берётся). При `adiff ≤ шаг` — снап в цель. Сейчас реализована только средняя ветка (`overlay.ts:336-337`).
4. **Подсветка сектора**: `astep = 360/count`, `mmul = count > 5 ? count/6 : 1.25`, отклонение сектора `adiff = min((astep·(i-1)-cangle) % 360, (cangle-astep·(i-1)) % 360)`. Масштаб: `adiff ≤ astep/2` → `1.10`; `astep/2 < adiff ≤ astep·mmul` → линейно гаснет к `1.0`; вне зоны `adiff > astep·mmul` → `0.95`; при отсутствии выбора (`active === -1`) все `0.95`. Шаг за кадр ограничен `±1/60` (аналог `ORMI_SetScaleSmoothly` при `XTScaleSpeed=0`). Цвет плитки/обводки — акцент (`overlay.css:64-67`).
5. **Центральная индикация**: иконка/подпись выбранного слота (`overlay.ts:251-289`); свечение и обводка центра — `opacity 0→1` за 300 мс и `1→0` за 300 мс, т.е. реальное `.sel-glow.on { opacity: 1 }` (сейчас 90 мс через `--hover`). Амплитуду OPie `0.5` не берём, чтобы не менять значение правила.
6. **Отмена**: курсор в мёртвой зоне (`< appearance.deadZone`, у OPie `< 40 px`) — выбора нет; отпускание закрывает меню зум-аутом, действие не выполняется.
7. **Подтверждение выбора**: действие вызывается немедленно (`invoke("execute_action")`), кольцо гаснет тем же зум-аутом 300 мс, а не мгновенно (`overlay.ts:385-391` — убрать `transition: none`).

## Границы
- Меняем: `src/overlay.ts` (open/close/указатель/сглаживание масштаба), `src/overlay.css` (`#stage`, `.ico`, `.node`, `--glow`, свечение). `appearance.zoomMs` = `XTZoomTime` в мс (100…600, `types.ts:33`, `overlay.ts:240`), `appearance.pointerSpeed` = прямой множитель (0.4…3), `appearance.deadZone` = радиус отмены. Новых полей конфига нет.
- Не трогаем: `src-tauri/src/*.rs`, `src/settings.ts`, `index.html`, схему конфига; путь к OPie — только чтение (без правок/создания/удаления); никаких git-операций.
- Техника: SVG/WebView2 — зум через `transform: scale()` на `#stage` с `transform-origin` из `overlay.ts:465`, альфа через `opacity`; разлёт — `translate` на **внутреннем** `g.node`, чтобы не затереть `translate(...)` внешнего узла.

## Пересборка .exe
1. `npm run build` (`package.json:6`, tsc --noEmit + vite → `dist`).
2. `npx tauri build --no-bundle` → `src-tauri\target\release\slider.exe`.
3. Копия в `release\Slider.exe` (перезапись; сейчас сборка от 12/1/2026 21:03).
4. Опционально `npx tauri build` → NSIS в `src-tauri\target\release\bundle\nsis\`. Источник: `README.md:75-79`, `tauri.conf.json` (`frontendDist: ../dist`, `targets: nsis`).

## Критерии приёмки
1. Открытие: кадр 1 — ≈2.37× и `alpha 0`, середина (t=150 мс) — ≈1.19×/0.5, конец — 1.0×/1.0; суммарно 300±30 мс; иконки появляются вместе с кольцом, без «лесенки».
2. Закрытие: 300±30 мс, масштаб до ≈1.75×, альфа до 0, секторы смещаются по касательной; нет мгновенного обрыва.
3. Указатель: на 180° доходит с замедлением; на <15° плавно, на >60° рывком; `rotate()` укладывается в формулу п.3.
4. Наведение: наведённый сектор ≈1.10×, соседние между 1.0 и 1.1, остальные 0.95; изменение за ≥2 кадра.
5. Центр: `opacity` свечения 0→1 за ~300 мс и 1→0 за ~300 мс (не 90 мс).
6. Курсор внутри `deadZone`: ни один сектор не подсвечен, после отпускания действие не запущено.
7. Выбор сектора + отпускание: приложение запускается сразу, кольцо гаснет зум-аутом.
8. `release\Slider.exe` существует, дата не старше `src-tauri\target\release\slider.exe`, `--demo` (`README.md:68`) показывает новую анимацию.

## Вне области
Подкольца/ghost-indication, multi-indication, sticky/fast-click, **`fastOpen` (длительность `XTZoomTime/2`, `OneRingIndication.lua:471`)** — в текущем триггере slider быстрого клика нет, параметр не реализуется; LBF-скины, тултипы, хоткеи WoW, `MIDisjoint`/`MISpinOnHide` как настройки, текстуры `gfx\*.tga`, `holdMs`, NSIS сверх п.4, тесты Rust.

## Допущения
- `MIScale`/`MISpinOnHide` считаем включёнными (в `ORI_OptionDefaults` это флаги, в конфиге игрока включены) — берём их поведение как эталон.
- Новых настроек не добавляем: используем существующие `zoomMs`, `pointerSpeed`, `deadZone`.
