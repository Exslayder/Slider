const RU = {
  "app.title": "Slider",

  "nav.menu": "Меню",
  "nav.general": "Общее",
  "nav.ring": "Кольцо",
  "nav.look": "Вид",
  "nav.about": "О программе",
  "aria.sections": "Разделы настроек",
  "aria.menu": "Меню разделов",

  "page.general.title": "Общее",
  "page.general.sub": "Кнопка вызова, порог удержания и поведение меню.",
  "page.ring.title": "Кольцо",
  "page.ring.sub": "Что открывается из секторов кругового меню.",
  "page.look.title": "Вид",
  "page.look.sub": "Акцент, размер кольца и анимация раскрытия.",
  "page.about.title": "О программе",
  "page.about.sub": "Версия, конфиг и сброс настроек.",

  "menu.title": "Меню",
  "menu.enabled": "Меню включено",
  "menu.enabled.sub": "Пока выключено, кнопка вызова работает как обычно.",
  "menu.trigger": "Кнопка вызова",
  "menu.hold": "Порог удержания",
  "menu.hold.sub": "Сколько держать кнопку, прежде чем меню начнёт открываться. На анимацию не влияет.",
  "menu.swallow": "Перехватывать кнопку",
  "menu.swallow.sub": "Короткий клик всё равно сработает как обычно.",
  "hint": "{short} · удержание {ms} мс",

  "behavior.title": "Поведение",
  "behavior.fullscreen": "Отключать в полноэкранных приложениях",
  "behavior.fullscreen.sub": "Меню не открывается в играх и на полном экране. Выключите — и оно заработает везде.",
  "behavior.autostart": "Запускать вместе с Windows",
  "behavior.autostart.sub": "Свёрнуто в трей, без окна настроек.",
  "behavior.language": "Язык интерфейса",
  "behavior.language.sub": "Названия секторов в меню и подписи под центром.",

  "ring.title": "Секторы",
  "ring.sub": "Пустой слот скрывается из меню. Без путей кольцо не откроется.",
  "ring.add": "Добавить сектор",
  "ring.empty": "Добавьте хотя бы один сектор с путём — иначе меню не откроется.",

  "slot.sector": "Сектор {n}",
  "slot.name": "Название сектора {n}",
  "slot.kind": "Тип сектора {n}",
  "slot.path": "Путь сектора {n}",
  "slot.path.ph": "C:\\путь\\к\\файлу.exe",
  "slot.url.ph": "https://… или ms-settings:",
  "slot.browse": "Обзор",
  "slot.remove": "Удалить сектор {n}",
  "slot.icon": "Сменить иконку",
  "slot.iconAria": "Иконка сектора {n}",
  "slot.iconClear": "Убрать свою иконку",
  "kind.app": "Приложение",
  "kind.file": "Файл",
  "kind.folder": "Папка",
  "kind.url": "Ссылка",

  "look.accent": "Акцент",
  "look.color": "Цвет подсветки",
  "look.color.sub": "Выбранный сектор, указатель и центр меню.",
  "look.custom": "Свой цвет",
  "look.custom.sub": "Любой оттенок для акцента.",
  "look.geometry": "Геометрия",
  "look.scale": "Масштаб кольца",
  "look.scale.sub": "Общий масштаб кольца, иконок и указателя. 100% — как есть.",
  "look.radius": "Радиус кольца",
  "look.radius.sub": "Расстояние от центра до иконок.",
  "look.dead": "Центр отмены",
  "look.dead.sub": "Зона, в которой меню ничего не выбирает.",
  "look.motion": "Иконки и анимация",
  "look.iconSize": "Размер иконки",
  "look.iconSize.sub": "Сторона плитки сектора. Для крупных иконок увеличьте радиус кольца.",
  "look.zoom": "Анимация раскрытия",
  "look.zoom.sub": "Длительность анимации кольца после срабатывания — открытие и закрытие.",
  "look.pspeed": "Скорость указателя",
  "look.pspeed.sub": "Как быстро стрелка догоняет курсор.",
  "look.centerIcon": "Иконка в центре",
  "look.centerIcon.sub": "Плитка выбранного сектора в середине кольца.",
  "look.caption": "Название иконки",
  "look.caption.sub": "Показывать название выбранного сектора рядом с иконкой.",

  "about.version": "Версия",
  "about.version.sub": "Круговое меню для Windows. Работает поверх окон, не забирая фокус.",
  "about.config": "Конфиг",
  "about.openFolder": "Открыть папку",
  "about.reset": "Сброс",
  "about.resetRow": "Вернуть настройки по умолчанию",
  "about.resetRow.sub": "Секторы, вид и поведение станут как после установки.",
  "about.resetBtn": "Сбросить",
  "about.note":
    "Удаление: выход из трея, удалить папку программы и, если нужен, ключ автозапуска.",

  "toast.error": "Ошибка: {msg}",
  "err.emptyTarget": "У действия не указан путь.",
  "err.execFailed": "Не удалось запустить.",
  "err.autostartWrite": "Не удалось включить автозапуск.",
  "err.autostartDelete": "Не удалось отключить автозапуск.",
  "err.openFailed": "Не удалось открыть папку.",
  "toast.maxSector": "Максимум 12 секторов",
  "toast.resetConfirm": "Вернуть все настройки к значениям по умолчанию?",
  "toast.reset": "Сброшено",

  "capture.press": "Нажмите кнопку…",
  "capture.cancel": "Esc — отмена",
  "capture.assign": "назначить",

  "mouse.right": "Правая кнопка мыши",
  "mouse.middle": "Средняя кнопка мыши",
  "mouse.left": "Левая кнопка мыши",
  "mouse.x1": "Боковая кнопка X1",
  "mouse.x2": "Боковая кнопка X2",
  "short.right": "ПКМ",
  "short.middle": "СКМ",
  "short.left": "ЛКМ",
  "short.x1": "X1",
  "short.x2": "X2",
  "short.key": "клавиша",

  "vk.space": "Пробел",
  "vk.menu": "Контекст",
  "vk.winRight": "Win (правый)",
  "vk.key": "Клавиша {n}",

  "unit.ms": "{value} мс",
  "unit.speed": "×{value}",
  "unit.percent": "{value}%",
} as const;

export type Lang = "ru" | "en";
export type Key = keyof typeof RU;

const EN: Record<Key, string> = {
  "app.title": "Slider",

  "nav.menu": "Menu",
  "nav.general": "General",
  "nav.ring": "Ring",
  "nav.look": "Appearance",
  "nav.about": "About",
  "aria.sections": "Settings sections",
  "aria.menu": "Section menu",

  "page.general.title": "General",
  "page.general.sub": "Trigger button, hold threshold and menu behaviour.",
  "page.ring.title": "Ring",
  "page.ring.sub": "What the sectors of the radial menu open.",
  "page.look.title": "Appearance",
  "page.look.sub": "Accent, ring size and the open animation.",
  "page.about.title": "About",
  "page.about.sub": "Version, config and reset.",

  "menu.title": "Menu",
  "menu.enabled": "Menu enabled",
  "menu.enabled.sub": "While off, the trigger button works as usual.",
  "menu.trigger": "Trigger button",
  "menu.hold": "Hold threshold",
  "menu.hold.sub": "How long the button must be held before the menu starts to open. Does not affect the animation.",
  "menu.swallow": "Intercept the button",
  "menu.swallow.sub": "A short click still works as usual.",
  "hint": "{short} · hold {ms} ms",

  "behavior.title": "Behaviour",
  "behavior.fullscreen": "Disable in fullscreen apps",
  "behavior.fullscreen.sub": "The menu stays off in games and on fullscreen. Turn it off to let the menu work everywhere.",
  "behavior.autostart": "Start with Windows",
  "behavior.autostart.sub": "Hidden in the tray, no settings window.",
  "behavior.language": "Interface language",
  "behavior.language.sub": "Sector titles in the menu and the centre caption.",

  "ring.title": "Sectors",
  "ring.sub": "An empty slot is hidden from the menu. With no paths the ring never opens.",
  "ring.add": "Add sector",
  "ring.empty": "Add at least one sector with a path, otherwise the menu will not open.",

  "slot.sector": "Sector {n}",
  "slot.name": "Sector {n} name",
  "slot.kind": "Sector {n} type",
  "slot.path": "Sector {n} path",
  "slot.path.ph": "C:\\path\\to\\file.exe",
  "slot.url.ph": "https://… or ms-settings:",
  "slot.browse": "Browse",
  "slot.remove": "Delete sector {n}",
  "slot.icon": "Change icon",
  "slot.iconAria": "Sector {n} icon",
  "slot.iconClear": "Remove custom icon",
  "kind.app": "Application",
  "kind.file": "File",
  "kind.folder": "Folder",
  "kind.url": "Link",

  "look.accent": "Accent",
  "look.color": "Highlight colour",
  "look.color.sub": "Selected sector, pointer and the menu centre.",
  "look.custom": "Custom colour",
  "look.custom.sub": "Any shade for the accent.",
  "look.geometry": "Geometry",
  "look.scale": "Ring scale",
  "look.scale.sub": "Overall scale of the ring, icons and pointer. 100% keeps the current look.",
  "look.radius": "Ring radius",
  "look.radius.sub": "Distance from the centre to the icons.",
  "look.dead": "Cancel zone",
  "look.dead.sub": "Inside this zone the menu selects nothing.",
  "look.motion": "Icons and motion",
  "look.iconSize": "Icon size",
  "look.iconSize.sub": "Side of a sector tile. For large icons, increase the ring radius.",
  "look.zoom": "Open animation",
  "look.zoom.sub": "How long the ring animates after the trigger — both opening and closing.",
  "look.pspeed": "Pointer speed",
  "look.pspeed.sub": "How fast the arrow catches the cursor.",
  "look.centerIcon": "Centre icon",
  "look.centerIcon.sub": "Tile of the selected sector in the ring centre.",
  "look.caption": "Icon title",
  "look.caption.sub": "Show the selected sector title next to its icon.",

  "about.version": "Version",
  "about.version.sub": "Radial menu for Windows. Sits above windows without taking focus.",
  "about.config": "Config",
  "about.openFolder": "Open folder",
  "about.reset": "Reset",
  "about.resetRow": "Restore default settings",
  "about.resetRow.sub": "Sectors, appearance and behaviour return to defaults.",
  "about.resetBtn": "Reset",
  "about.note":
    "Uninstall: quit from the tray, delete the program folder and, if needed, the autostart key.",

  "toast.error": "Error: {msg}",
  "err.emptyTarget": "The action has no target path.",
  "err.execFailed": "Could not start the item.",
  "err.autostartWrite": "Could not enable autostart.",
  "err.autostartDelete": "Could not disable autostart.",
  "err.openFailed": "Could not open the folder.",
  "toast.maxSector": "Up to 12 sectors",
  "toast.resetConfirm": "Restore all settings to their defaults?",
  "toast.reset": "Reset",

  "capture.press": "Press a button…",
  "capture.cancel": "Esc to cancel",
  "capture.assign": "assign",

  "mouse.right": "Right mouse button",
  "mouse.middle": "Middle mouse button",
  "mouse.left": "Left mouse button",
  "mouse.x1": "Mouse button X1",
  "mouse.x2": "Mouse button X2",
  "short.right": "RMB",
  "short.middle": "MMB",
  "short.left": "LMB",
  "short.x1": "X1",
  "short.x2": "X2",
  "short.key": "key",

  "vk.space": "Space",
  "vk.menu": "Menu",
  "vk.winRight": "Win (right)",
  "vk.key": "Key {n}",

  "unit.ms": "{value} ms",
  "unit.speed": "×{value}",
  "unit.percent": "{value}%",
};

const DICT: Record<Lang, Record<Key, string>> = { ru: RU, en: EN };

export function t(lang: Lang, key: Key, vars?: Record<string, string | number>): string {
  const text = DICT[lang][key] ?? RU[key] ?? key;
  if (!vars) return text;
  return text.replace(/\{(\w+)\}/g, (whole, name: string) =>
    name in vars ? String(vars[name]) : whole,
  );
}

export function applyDom(lang: Lang) {
  document.documentElement.lang = lang;
  document.title = t(lang, "app.title");

  document.querySelectorAll<HTMLElement>("[data-i18n]").forEach((el) => {
    const key = el.dataset.i18n as Key | undefined;
    if (key) el.textContent = t(lang, key);
  });

  document.querySelectorAll<HTMLElement>("[data-i18n-aria]").forEach((el) => {
    const key = el.dataset.i18nAria as Key | undefined;
    if (key) el.setAttribute("aria-label", t(lang, key));
  });
}
