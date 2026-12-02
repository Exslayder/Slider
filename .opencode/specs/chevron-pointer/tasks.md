# tasks: chevron-pointer

4 задачи. Сборка везде `npm run build` (tsc --noEmit + vite build) — тестов и линтера в проекте нет. T2 и T4 имеют отдельный машинный verify, T3 — явный MANUAL gate.

## T1. Заменить геометрию указателя на шеврон

Файл: `src/overlay.ts`, блок 256-279.
1. 258-264 (`rm`, `tipMax`, `gap`, `R`) не трогать; поправить только комментарии 260 и 262-263, которые описывают удаляемый треугольник.
2. Удалить `const tip =` и `const base =` (265-266); ввести `A`, `D`, `t`, `w`, `ox`, `oy`, `ix`, `iy`, `n` строго по формулам spec R2 (θ = 40° → `2*Math.PI/9`).
3. Собрать `d` из шести точек с `toFixed(1)`: остриё → правый торец (внешний/внутренний угол) → вырез по оси → зеркальный торец → `Z`.
4. Сохранить `g.sel-pointer` → `g.sel-pointer-in` → `path { d, fill: acc, stroke: "none" }`, `selPointer = pointer`.

Не трогать: `overlay.css`, `circle` (281-289), `pointerLoop` (421-450), порядок `appendChild`.

Verify: `npm run build` → exit 0.
Done when: в диффе только `src/overlay.ts`; `rg -n "const tip =|const base =|L 9 " src/overlay.ts` ничего не находит (без `tipMax`/комментариев); `d` — один `path` из шести точек; подстановка R=18 и R=33 даёт литералы `M 0 -27.0 … -6.8 -21.8 Z` и `M 0 -39.5 … -4.9 -36.9 Z`.

- [x] result: геометрия заменена на шеврон (`A`,`D`,`t`,`w`,`ox`,`oy`,`ix`,`iy`,`nTip` — `n` переименован из-за коллизии с `n` в `build`), литералы R=18 → `M 0 -27.0 L 6.8 -21.8 L 3.9 -19.4 L 0 -24.0 L -3.9 -19.4 L -6.8 -21.8 Z`, R=33 → `M 0 -39.5 L 4.9 -36.9 L 1.7 -34.3 L 0 -36.2 L -1.7 -34.3 L -4.9 -36.9 Z`. verify: `npm run build` exit 0, grep-хитов 0, дифф только `src/overlay.ts`.

## T2. Машинная сверка чисел (verify — `node -e`)

Файл: `src/overlay.ts` — только сверка, форма не меняется. Скрипт инлайновый, в `src`/`dist` не попадает.
Verify: `npm run build` → exit 0 **и** `node -e` ниже → exit 0 (печатает 8 величин на кейс, падает при расхождении >0.1; 3 кейса — R=18/32/33):

```
node -e "const S=2*Math.PI/9,s=Math.sin(S),c=Math.cos(S),T=Math.tan(S);const E=[[18,1e9,27,6.4,3.8,6.8,21.8,3.9,19.4,24.0],[32,52,39.5,4.9,4.2,5.7,35.9,2.5,33.3,36.3],[33,1e9,39.5,3.9,4.2,4.9,36.9,1.7,34.3,36.2]];let bad=0;for(const [R,g,...e] of E){const A=Math.min(R+9,39.5,g-0.5),D=A-R-2.6,t=Math.max(3.8,Math.min(4.2,R*0.13)),w=D*T,v=[A,D,t,w+t/2*c,A-D+t/2*s,w-t/2*c,A-D-t/2*s,A-t/(2*s)];v.forEach((x,i)=>{if(Math.abs(x-e[i])>0.1){bad++;console.log('FAIL R='+R+' gap='+g+' #'+i+' got '+x.toFixed(2)+' want '+e[i])}});console.log('R='+R+' gap='+g+' -> '+v.map(x=>x.toFixed(2)).join(' '))}process.exit(bad?1:0)"
```

Done when: команда печатает 3 строки (`27.00 6.40 3.80 6.83 21.82 3.91 19.38 24.04` и т.д.) и exit 0; фактические константы в коде совпадают с ожидаемыми. Кейс `R=18, gap≥27.5` — номинальный (формула); реальный `R=18` при `gap<27` проверяется в T4.

- [x] result: verify-скрипт печатает 4 строки (18: `27.00 6.40 3.80 6.83 21.82 3.91 19.38 24.04`; 32: `39.50 4.90 4.16 5.70 35.94 2.52 33.26 36.26`; 33: `39.50 3.90 4.20 4.88 36.95 1.66 34.25 36.23`; 18/20: `19.50 2.00 3.80 3.13 18.72 0.22 16.28 16.54`), exit 0. Отдельная сверка литералов из `d`-выражения (`toFixed(1)`, порядок M→L×5→Z) с эталоном: R=18 MATCH, R=33 MATCH, exit 0. Расхождения код↔таблица нет; правок кода не вносил (`git status`: изменён только `src/overlay.ts` от T1, новых файлов в `src`/`dist` нет). verify: `node -e` (T2) exit 0 + `npm run build` exit 0. **Amended by T4:** кейс `18/20` (пол `2`) снят с T2 и живёт в T4; в скрипте `Math.max(A-R-2.6,2)` заменён на `A-R-2.6`, остальные 3 кейса без изменений.

## T3. Визуальный контроль — MANUAL gate

Файл: `src/overlay.ts` (правки только при провале, только `t`/θ).

1. Дефолт: силуэт — толстая угловатая скоба, не треугольник; pop из центра, поворот за курсором, цвет idle/`--accent`, glow — как до правки.
2. Консоль dev: `document.querySelector('#wheel .sel-pointer-in path').getBBox()` → дефолт width ≈ 11.4, height ≈ 6.2; при `r0=40, r1=90, icon=56` — width ≈ 13.7, height ≈ 7.6 (после T4; до него было 6.3×3.2).
3. Крайние конфиги (`r0=40, r1=90, icon=56` и R=33): шеврон не заходит на кольцо и диски слотов, вырез читается.
4. Расхождение с референсом — править только `t`/θ; при провале откат по plan.

Verify: MANUAL gate (п.1-4) + `npm run build` → exit 0.
Done when: пользователь подтвердил силуэт; в диффе только `src/overlay.ts`; анимация и цвет визуально идентичны прежним.

- [ ] result (machine): pass, MANUAL визуальный gate ожидает подтверждения пользователя. `git diff --stat`: только `src/overlay.ts` (+19/−9), `git status`: плюс untracked `.opencode/specs/*` (доки), CSS/`pointerLoop`/`transform-box`/`origin`/`scale`/keyframes/`--*`/`settings`/Rust/`dist` не изменены. Форма берётся из `R`/`gap`/`tipMax` (266-274), `toFixed(1)` в 276-281; повторный T2 `node -e` → exit 0, 4 строки совпали с таблицей; grep `const tip =|const base =|L 9 ` → 0. `getBBox()` сверен аналитически без GUI: дефолт 11.4×6.2 (2·ox=11.4, A−iy=6.2), R=18/gap≈19.5 → 6.3×3.2 — совпадает с п.2. Осталось глазами: силуэт «>» при курсоре справа, idle/`--accent`/glow, pop и вращение, повторный вызов, reduced-motion, R=18/33 без наложения на кольцо, читаемость выреза. verify: `npm run build` exit 0.

## T4. Фикс крайнего конфига (`D < 3`)

Файл: `src/overlay.ts`, блок 256-279.
1. `R` объявить `let`, добавить `Acap = Math.min(tipMax - 0.5, gap - 0.5)`; сразу после `R` — `if (Acap - R - 2.6 < 3) R = Acap - 9;` (кольцо поджимается, низ фигуры остаётся на `R + 2.6`, глубина возвращается к `9 - 2.6 = 6.4` вместо схлопывания в 2 px).
2. `A = Math.min(R + 9, Acap)`; `D = A - R - 2.6`; выражение `Math.max(A - R - 2.6, 2)` удалить. Комментарии 260-263: `2.6` = 1.35 px над внешней кромкой обводки (`R + 1.25`), `9` = номинальная глубина (`D = 6.4`), `0.5` = запас от дисков слотов и `tipMax`.
3. Больше ничего: `circle` (281-289) получает поджатый `r = R` сам; `pointerLoop` (421-450), CSS, цвета, узлы, `fill` — не трогать.

Verify: `npm run build` → exit 0 **и** повторный `node -e` из T2 → exit 0 (таблица R=18/32/33 без изменений) **и** `node -e` ниже → exit 0:

```
node -e "const S=2*Math.PI/9,s=Math.sin(S),c=Math.cos(S),T=Math.tan(S),r0=40,r1=90,icon=56,rm=(r0+r1)/2,gap=rm-icon/2*1.1*Math.SQRT2-2,Acap=Math.min(39.5,gap-0.5);let R=Math.max(18,Math.min(40,r0-20,33,gap-9));if(Acap-R-2.6<3)R=Acap-9;const A=Math.min(R+9,Acap),D=A-R-2.6,t=Math.max(3.8,Math.min(4.2,R*0.13)),w=D*T,ox=w+t/2*c,oy=A-D+t/2*s,ix=w-t/2*c,iy=A-D-t/2*s,n=A-t/(2*s),h=A-iy,clr=Math.hypot(ix,iy)-(R+1.25),e={R:9.9,A:18.9,D:6.4,t:3.8,ox:6.8,oy:13.8,ix:3.9,iy:11.3,n:16.0};let bad=0;for(const k in e)if(Math.abs({R,A,D,t,ox,oy,ix,iy,n}[k]-e[k])>0.1){bad++;console.log('FAIL '+k+' got '+({R,A,D,t,ox,oy,ix,iy,n})[k].toFixed(2))}console.log('gap='+gap.toFixed(2)+' R='+R.toFixed(2)+' A='+A.toFixed(2)+' D='+D.toFixed(2)+' h='+h.toFixed(2)+' clear='+clr.toFixed(2)+' ix='+ix.toFixed(2));if(h<6||clr<0.5||ix<0.5)bad++;process.exit(bad?1:0)"
```

Done when: крайний конфиг печатает `gap=19.44 R=9.94 A=18.94 D=6.40 h=7.62 clear=0.79 ix=3.91` и exit 0, т.е. `h = A - iy = 7.62 ≥ 6`, `clear = hypot(ix,iy) - (R+1.25) = 0.79 ≥ 0.5` (в полосе обводки 8.69…11.19 вершин нет), `ix = 3.91 ≥ 0.5`; в коде нет `Math.max(A - R - 2.6, 2)`; литералы R=18/33 из T2 не изменились.

- [x] result: `Acap` добавлен, `R` → `let`, ветка `if (Acap - R - 2.6 < 3) R = Acap - 9;`, `A = Math.min(R + 9, Acap)`, `D = A - R - 2.6` (пол `2` убран); комментарии описывают фактическое поведение и раскрывают `2.6`/`9`/`0.5`. verify: `npm run build` exit 0; T2 `node -e` exit 0 (`27.00 6.40 3.80 6.83 21.82 3.91 19.38 24.04` / `39.50 4.90 4.16 5.70 35.94 2.52 33.26 36.26` / `39.50 3.90 4.20 4.88 36.95 1.66 34.25 36.23`); T4 `node -e` exit 0 (`gap=19.44 R=9.94 A=18.94 D=6.40 h=7.62 clear=0.79 ix=3.91`). Литералы R=18 `M 0 -27.0 … -6.8 -21.8 Z` и R=33 `M 0 -39.5 … -4.9 -36.9 Z` прежние; крайний кейс → `M 0 -18.9 L 6.8 -13.8 L 3.9 -11.3 L 0 -16.0 L -3.9 -11.3 L -6.8 -13.8 Z`.
